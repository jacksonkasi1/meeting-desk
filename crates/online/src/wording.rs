//! What is asked and how the answer is cleaned.

use md_types::{Prompt, PICTURE_TOKENS};

/// Said to both apps, whose models are used to working on a computer.
pub const TEXT_ONLY: &str =
    "Answer with text only. Never use tools, run commands, or read or write files.";

/// The instructions. A model on this Mac is held to a grammar while it
/// writes; an online one can only be told.
pub fn instructions(prompt: &Prompt) -> String {
    match &prompt.grammar {
        None => prompt.instructions.clone(),
        Some(grammar) => format!(
            "{}\n\nA program reads your answer. Write nothing before or after it, and no code \
             block. It has to match this GBNF grammar exactly:\n{grammar}",
            prompt.instructions
        ),
    }
}

/// Without a code block or a remark around an answer that has a fixed form.
pub fn answer<'a>(text: &'a str, prompt: &Prompt) -> &'a str {
    let text = text.trim();
    let Some(grammar) = &prompt.grammar else {
        return text;
    };
    let is_object = grammar.contains("\"{");
    match (text.find('{'), text.rfind('}')) {
        (Some(start), Some(end)) if is_object && start < end => &text[start..=end],
        _ => text,
    }
}

/// About all that is sent with a question, pictures included.
pub fn size(prompt: &Prompt) -> u32 {
    let pictures = u32::try_from(prompt.pictures.len()).unwrap_or(u32::MAX);
    tokens(&instructions(prompt))
        .saturating_add(tokens(&prompt.material))
        .saturating_add(pictures.saturating_mul(PICTURE_TOKENS))
}

/// A careful guess: the apps do not say how they count. Letters outside
/// English often take a token each.
pub fn tokens(text: &str) -> u32 {
    let (mut plain, mut other) = (0usize, 0usize);
    for c in text.chars() {
        if c.is_ascii() {
            plain += 1;
        } else {
            other += 1;
        }
    }
    u32::try_from(plain.div_ceil(3) + other).unwrap_or(u32::MAX)
}
