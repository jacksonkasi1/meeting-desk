//! What every step of an answer needs: the model, the store and a way to stop.

use super::LiveWords;
use crate::text::SPARE_TOKENS;
use md_store::Store;
use md_types::*;
use serde::de::DeserializeOwned;

/// Tells whoever waits how far it is.
pub(crate) enum Step<'a> {
    /// The model gets words of this meeting.
    Reads(&'a str),
    /// The material is there, and the answer begins.
    Writing,
    /// All of the answer so far, with the sources its numbers name.
    SoFar(&'a str, &'a [AssistantSource]),
}

/// Gets the text so far and a way to tell it.
pub type SoFar<'a> = &'a mut dyn FnMut(&str, &mut dyn FnMut(Step));

pub(crate) struct Mind<'a> {
    pub model: &'a mut dyn TextProvider,
    pub store: &'a Store,
    pub live: Option<&'a LiveWords>,
    pub cancel: &'a CancelToken,
    pub tell: &'a mut dyn FnMut(Step),
}

/// A model of this size writes slowly and keeps the graphics chip busy.
const LARGE: u64 = 6_000_000_000;
/// Tokens such a model writes in one answer during a recording.
const BRIEF: u32 = 600;

impl Mind<'_> {
    /// Whether the live words of a recording would wait for this model.
    pub fn has_to_be_brief(&self) -> bool {
        self.live.is_some_and(|l| l.running) && self.model.descriptor().memory_bytes > LARGE
    }

    /// So that the answer goes when the meeting is deleted. To be called for
    /// everything of a meeting that is put into a prompt.
    pub fn reads<'b>(&mut self, meetings: impl IntoIterator<Item = &'b str>) {
        for id in meetings {
            (self.tell)(Step::Reads(id));
        }
    }

    pub fn count(&mut self, text: &str) -> Result<u32> {
        self.model.count_tokens(text, self.cancel)
    }

    /// Tokens left for the material beside these instructions and an answer.
    pub fn room(&mut self, instructions: &str, answer: u32) -> Result<u32> {
        let used = self.count(instructions)? + answer + SPARE_TOKENS;
        Ok(self.model.context_tokens().saturating_sub(used))
    }

    /// The most an answer may take of a small context.
    pub fn answer_tokens(&self, wanted: u32) -> u32 {
        wanted.min(self.model.context_tokens() / 3)
    }

    /// An answer in a fixed form. None when it was twice of no use: the
    /// caller then says what could not be done.
    pub fn read<T: DeserializeOwned, U>(
        &mut self,
        instructions: &str,
        material: String,
        grammar: String,
        max_tokens: u32,
        check: impl Fn(T) -> Option<U>,
    ) -> Result<Option<U>> {
        let mut prompt = Prompt {
            instructions: instructions.into(),
            material,
            grammar: Some(grammar),
            max_tokens: self.answer_tokens(max_tokens),
        };
        self.fits(&prompt)?;
        for _ in 0..2 {
            self.cancel.check()?;
            let answer = self.model.generate(&prompt, self.cancel)?;
            // The reason is dropped: it could quote the meeting.
            if let Some(good) = serde_json::from_str(answer.trim()).ok().and_then(&check) {
                return Ok(Some(good));
            }
            // Unchanged, the same question would get the same answer.
            prompt
                .instructions
                .push_str("\n\nFollow the rules exactly, and give the complete JSON object.");
        }
        Ok(None)
    }

    /// One answer, without a second try.
    pub fn once(&mut self, prompt: &Prompt) -> Result<String> {
        self.fits(prompt)?;
        self.cancel.check()?;
        self.model.generate(prompt, self.cancel)
    }

    /// Plain text. `so_far` is called with all of it while it is written.
    pub fn write(
        &mut self,
        instructions: &str,
        material: String,
        max_tokens: u32,
        so_far: SoFar,
    ) -> Result<String> {
        let max_tokens = match self.has_to_be_brief() {
            true => max_tokens.min(BRIEF),
            false => max_tokens,
        };
        let prompt = Prompt {
            instructions: instructions.into(),
            material,
            grammar: None,
            max_tokens: self.answer_tokens(max_tokens),
        };
        self.fits(&prompt)?;
        (self.tell)(Step::Writing);
        let mut last = String::new();
        let tell = &mut *self.tell;
        let mut keep = |text: &str| {
            text.clone_into(&mut last);
            so_far(text, tell);
        };
        match self.model.generate_live(&prompt, &mut keep, self.cancel) {
            // It had more to say than it may. What there is still helps.
            Err(e) if e.code == ErrorCode::Internal && !last.is_empty() => {
                Ok(complete_part(&last).into())
            }
            other => other,
        }
    }

    fn fits(&mut self, prompt: &Prompt) -> Result<()> {
        let room = self.room(&prompt.instructions, prompt.max_tokens)?;
        if self.count(&prompt.material)? > room {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "This is too long for the chosen summary model.",
            ));
        }
        Ok(())
    }
}

/// Up to the last sentence or line that is finished.
fn complete_part(text: &str) -> &str {
    let end = text.rfind(['\n', '.', '!', '?', '।', '。']);
    match end {
        Some(at) if at > text.len() / 2 => {
            let last = text[at..].chars().next().map_or(0, char::len_utf8);
            text[..at + last].trim_end()
        }
        _ => text,
    }
}
