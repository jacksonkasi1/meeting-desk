//! What the text model is asked to write about one meeting, and how its
//! answers are read. The model never decides anything: its words are checked here, and what was said
//! in a meeting reaches it only as material.

mod day;
mod seen;
mod shape;
mod split;
mod summary;

pub(crate) use day::{day, start_of_day, weekday};
pub(crate) use seen::Seen;
pub(crate) use shape::{CHAR, FOLDER, LINE, OVERVIEW, OWNER, POINTS, TITLE};
pub(crate) use summary::{enough_words, write, FEWEST_LETTERS};

use md_types::*;
use serde::de::DeserializeOwned;
use serde_json::Value;

/// For the marks a runtime puts around a prompt, and for words that count
/// differently once they are joined.
pub(crate) const SPARE_TOKENS: u32 = 256;

/// What was said cannot end the material early or pretend to be one of the
/// marks a model is steered with: those all need angle brackets.
pub(crate) fn plain(text: &str) -> String {
    let words: Vec<_> = text.split_whitespace().collect();
    words.join(" ").replace('<', "(").replace('>', ")")
}

/// "null" where nothing should stand. Models write the word although the form
/// has a real null for it.
pub(crate) fn is_nothing(text: &str) -> bool {
    let bare = text.trim_matches(|c: char| !c.is_alphanumeric());
    ["null", "undefined", "nil"]
        .iter()
        .any(|word| bare.eq_ignore_ascii_case(word))
}

/// Reads an answer, with such words as the nothing they mean. The one way for
/// JSON of a model into this application.
pub(crate) fn from_json<T: DeserializeOwned>(answer: &str) -> Option<T> {
    fn real(value: Value) -> Value {
        match value {
            Value::String(text) if is_nothing(&text) => Value::Null,
            Value::Array(items) => {
                let items = items.into_iter().map(real);
                Value::Array(items.filter(|v| !v.is_null()).collect())
            }
            Value::Object(fields) => {
                Value::Object(fields.into_iter().map(|(k, v)| (k, real(v))).collect())
            }
            other => other,
        }
    }
    let value = serde_json::from_str(answer.trim()).ok()?;
    serde_json::from_value(real(value)).ok()
}

/// How much of the context an answer may take.
fn answer_tokens(model: &dyn TextProvider) -> u32 {
    (model.context_tokens() / 3).min(3000)
}

/// Tokens left for the material of a prompt with these instructions.
fn room_for_material(
    model: &mut dyn TextProvider,
    instructions: &str,
    cancel: &CancelToken,
) -> Result<u32> {
    let used = model.count_tokens(instructions, cancel)? + answer_tokens(model) + SPARE_TOKENS;
    Ok(model.context_tokens().saturating_sub(used))
}

/// Asks once more when the answer cannot be used.
fn ask<T: DeserializeOwned>(
    model: &mut dyn TextProvider,
    mut prompt: Prompt,
    cancel: &CancelToken,
    check: impl Fn(T) -> Option<T>,
) -> Result<T> {
    for _ in 0..2 {
        cancel.check()?;
        let answer = model.generate(&prompt, cancel)?;
        // The reason is dropped: it could quote the meeting.
        if let Some(good) = from_json(&answer).and_then(&check) {
            return Ok(good);
        }
        // Unchanged, the same question could get the same answer.
        prompt
            .instructions
            .push_str("\n\nAnswer with the complete JSON object only, and keep it short.");
    }
    Err(
        AppError::internal("The summary model gave no usable answer.")
            .with_action("Try again, or choose another summary model in AI Models."),
    )
}
