//! Improving a text a person selected or types in another app: the card with
//! a new version, what the app remembers of how they write, and the check of
//! spelling and grammar. See docs/writing.md.

use crate::{AppError, Appearance, DictationHelp, ErrorCode};
use serde::{Deserialize, Serialize};
use std::fmt;
use ts_rs::TS;

/// What the app keeps of how a person writes. Off until they turn it on, and
/// saved with the other settings, which are encrypted.
#[derive(Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct WritingMemory {
    pub on: bool,
    /// Dictated words are also written in this style, where no other style
    /// is chosen.
    pub dictation: bool,
    /// The person's own instructions for every new version.
    pub prompt: String,
    pub notes: Vec<MemoryNote>,
}

/// One thing that is remembered.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryNote {
    pub kind: MemoryKind,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum MemoryKind {
    /// A rule in the person's words, such as "No exclamation marks".
    Rule,
    /// A text they wrote or accepted, as an example of how they write.
    Example,
}

/// Never shows what is remembered.
impl fmt::Debug for WritingMemory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "WritingMemory({}, {} notes)", self.on, self.notes.len())
    }
}

impl fmt::Debug for MemoryNote {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MemoryNote({:?}, {} bytes)", self.kind, self.text.len())
    }
}

pub const MEMORY_NOTES: usize = 40;
/// Examples that were learned; the oldest goes first. Rules are never removed
/// by the app.
pub const MEMORY_EXAMPLES: usize = 12;
pub const MEMORY_NOTE_LETTERS: usize = 600;
pub const MEMORY_PROMPT_LETTERS: usize = 2000;
/// Shorter texts say little about a style.
const EXAMPLE_WORDS: usize = 6;
/// What a model is given of it at most.
const GUIDANCE_LETTERS: usize = 2400;
const GUIDANCE_EXAMPLES: usize = 3;

fn cut(text: &str, letters: usize) -> String {
    text.trim().chars().take(letters).collect()
}

impl WritingMemory {
    /// As it may be saved: nothing empty, nothing twice, nothing too long.
    pub fn checked(mut self) -> Result<Self, AppError> {
        self.prompt = cut(&self.prompt, MEMORY_PROMPT_LETTERS);
        let mut notes: Vec<MemoryNote> = vec![];
        for note in self.notes {
            let text = cut(&note.text, MEMORY_NOTE_LETTERS);
            if !text.is_empty() && !notes.iter().any(|n| n.text == text) {
                notes.push(MemoryNote { text, ..note });
            }
        }
        if notes.len() > MEMORY_NOTES {
            let message = format!("The writing memory holds at most {MEMORY_NOTES} entries.");
            return Err(
                AppError::new(ErrorCode::InvalidInput, message).with_action("Delete one first.")
            );
        }
        self.notes = notes;
        Ok(self)
    }

    /// Keeps a text a person accepted as an example of how they write. False
    /// when nothing was added: it is off, too short, or there already.
    pub fn learn(&mut self, text: &str) -> bool {
        let text = cut(text, MEMORY_NOTE_LETTERS);
        let known = self.notes.iter().any(|n| n.text == text);
        if !self.on || known || text.split_whitespace().count() < EXAMPLE_WORDS {
            return false;
        }
        let is_example = |n: &MemoryNote| n.kind == MemoryKind::Example;
        let examples = self.notes.iter().filter(|n| is_example(n)).count();
        let oldest = self.notes.iter().position(is_example);
        if let Some(oldest) = oldest.filter(|_| examples >= MEMORY_EXAMPLES) {
            self.notes.remove(oldest);
        }
        if self.notes.len() >= MEMORY_NOTES {
            return false;
        }
        self.notes.push(MemoryNote {
            kind: MemoryKind::Example,
            text,
        });
        true
    }

    /// What a model is told of it, or nothing while it is off or empty.
    /// `examples` are left out where a short description is needed.
    pub fn guidance(&self, examples: bool) -> Option<String> {
        if !self.on {
            return None;
        }
        let mut lines: Vec<String> = vec![];
        if !self.prompt.trim().is_empty() {
            lines.push(self.prompt.trim().to_owned());
        }
        let of = |kind| self.notes.iter().filter(move |n| n.kind == kind);
        lines.extend(of(MemoryKind::Rule).map(|n| format!("- {}", n.text)));
        if examples {
            // The newest say most about how they write now.
            let newest: Vec<&MemoryNote> = of(MemoryKind::Example).collect();
            let newest = newest.iter().rev().take(GUIDANCE_EXAMPLES).rev();
            for note in newest {
                lines.push(format!(
                    "An example of how this person writes:\n{}",
                    note.text
                ));
            }
        }
        let text = cut(&lines.join("\n"), GUIDANCE_LETTERS);
        (!text.is_empty()).then_some(text)
    }
}

/// Checking what is typed in other apps. Off until a person turns it on: the
/// app then reads the text field that has the cursor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct TypingCheck {
    pub on: bool,
    pub grammar: bool,
    /// Words that are right for this person.
    pub words: Vec<String>,
}

impl Default for TypingCheck {
    fn default() -> Self {
        Self {
            on: false,
            grammar: true,
            words: vec![],
        }
    }
}

pub const KNOWN_WORDS: usize = 500;
const KNOWN_WORD_LETTERS: usize = 60;

impl TypingCheck {
    pub fn checked(mut self) -> Self {
        let mut words: Vec<String> = vec![];
        for word in self.words {
            let word = cut(&word, KNOWN_WORD_LETTERS);
            if !word.is_empty() && !words.contains(&word) {
                words.push(word);
            }
        }
        // The newest stay.
        let extra = words.len().saturating_sub(KNOWN_WORDS);
        self.words = words.split_off(extra);
        self
    }

    /// False when it was known already.
    pub fn add(&mut self, word: &str) -> bool {
        let before = self.words.clone();
        self.words.push(word.to_owned());
        *self = self.clone().checked();
        self.words != before
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RewriteAction {
    FixGrammar,
    Rephrase,
    Shorter,
    Translate,
    /// As the person writes it themselves.
    Own,
}

/// What a person asks for on the card.
#[derive(Clone, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RewriteRequest {
    pub action: RewriteAction,
    /// Their own words, for `Own`.
    #[serde(default)]
    pub instruction: String,
    /// The English name of a language, for `Translate`.
    #[serde(default)]
    pub language: String,
}

impl fmt::Debug for RewriteRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "RewriteRequest({:?})", self.action)
    }
}

/// Who writes the new version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum RewriteModel {
    /// A model on this Mac.
    Local { name: String },
    /// One a person connected and chose for this. The text is sent to it.
    Online { name: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum IssueKind {
    Spelling,
    Grammar,
}

/// A mistake macOS found in a text. Places count UTF-16 units, as in
/// JavaScript and macOS.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TextIssue {
    pub kind: IssueKind,
    pub from: u32,
    pub length: u32,
    /// The best first. May be empty.
    pub suggestions: Vec<String>,
    /// What macOS says about a mistake of grammar.
    pub note: Option<String>,
}

impl fmt::Debug for TextIssue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "TextIssue({:?}, {} units)", self.kind, self.length)
    }
}

/// The text on the card and what is wrong in it.
#[derive(Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RewriteText {
    pub text: String,
    pub issues: Vec<TextIssue>,
    /// It differs from what is selected, so it can be inserted.
    pub changed: bool,
}

/// All the card shows when it opens.
#[derive(Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RewriteCard {
    /// Another number for every selection.
    pub id: u32,
    /// None when nothing could be read; `trouble` says why.
    pub text: Option<RewriteText>,
    pub trouble: Option<AppError>,
    pub help: Option<DictationHelp>,
    /// None when no model can write a new version now; `no_model` says why.
    pub model: Option<RewriteModel>,
    pub no_model: Option<AppError>,
    /// The writing memory is on, so an inserted text is remembered.
    pub remembers: bool,
    /// The card may read no settings, so it is told how the app looks.
    pub appearance: Appearance,
}

/// What became of pressing Insert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum RewriteInserted {
    /// It stands in place of the selection.
    Replaced,
    /// The selection or the app changed meanwhile, so it is on the clipboard.
    Copied,
    /// Neither worked.
    Kept,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rule(text: &str) -> MemoryNote {
        MemoryNote {
            kind: MemoryKind::Rule,
            text: text.into(),
        }
    }

    fn on() -> WritingMemory {
        WritingMemory {
            on: true,
            ..WritingMemory::default()
        }
    }

    #[test]
    fn nothing_is_remembered_until_it_is_turned_on() {
        let mut memory = WritingMemory::default();
        assert!(!memory.on && !memory.dictation);
        assert!(!memory.learn("We meet on Monday at ten in the usual room."));
        assert!(memory.notes.is_empty());
        memory.prompt = "Write British English.".into();
        assert_eq!(memory.guidance(true), None, "off means unused too");
    }

    #[test]
    fn an_accepted_text_becomes_an_example_once() {
        let mut memory = on();
        let text = "We meet on Monday at ten in the usual room.";
        assert!(memory.learn(text));
        assert!(!memory.learn(text), "known already");
        assert!(!memory.learn("Thanks a lot!"), "too short to show a style");
        assert_eq!(memory.notes.len(), 1);
        assert_eq!(memory.notes[0].kind, MemoryKind::Example);
    }

    #[test]
    fn old_examples_make_room_and_rules_stay() {
        let mut memory = on();
        memory.notes.push(rule("No exclamation marks"));
        for n in 0..MEMORY_EXAMPLES + 3 {
            assert!(memory.learn(&format!("This is the example number {n} of my writing.")));
        }
        let examples = memory
            .notes
            .iter()
            .filter(|n| n.kind == MemoryKind::Example);
        assert_eq!(examples.count(), MEMORY_EXAMPLES);
        assert_eq!(memory.notes[0], rule("No exclamation marks"));
        assert!(memory.notes[1].text.contains("number 3"), "the oldest went");
        let long = "word ".repeat(400);
        assert!(memory.learn(&long));
        let kept = memory.notes.last().unwrap().text.chars().count();
        assert!(kept <= MEMORY_NOTE_LETTERS);
    }

    #[test]
    fn a_model_is_told_the_prompt_the_rules_and_the_newest_examples() {
        let mut memory = on();
        memory.prompt = " Write British English. ".into();
        memory.notes.push(rule("No exclamation marks"));
        for n in 0..5 {
            memory.learn(&format!("This is the example number {n} of my writing."));
        }
        let all = memory.guidance(true).unwrap();
        assert!(all.starts_with("Write British English.\n- No exclamation marks\n"));
        assert!(!all.contains("number 1") && all.contains("number 2") && all.contains("number 4"));
        let short = memory.guidance(false).unwrap();
        assert_eq!(short, "Write British English.\n- No exclamation marks");
        assert_eq!(on().guidance(true), None, "nothing to say");
        let huge = WritingMemory {
            prompt: "x".repeat(5000),
            ..on()
        };
        assert!(huge.guidance(true).unwrap().chars().count() <= GUIDANCE_LETTERS);
    }

    #[test]
    fn what_is_saved_is_trimmed_and_bounded() {
        let memory = WritingMemory {
            notes: vec![rule(" a "), rule(""), rule("a"), rule("b")],
            prompt: "p".repeat(MEMORY_PROMPT_LETTERS + 9),
            ..on()
        };
        let memory = memory.checked().unwrap();
        assert_eq!(memory.notes, vec![rule("a"), rule("b")]);
        assert_eq!(memory.prompt.len(), MEMORY_PROMPT_LETTERS);
        let many = WritingMemory {
            notes: (0..=MEMORY_NOTES).map(|n| rule(&n.to_string())).collect(),
            ..on()
        };
        assert!(many.checked().is_err());
    }

    #[test]
    fn the_check_of_typing_is_off_and_keeps_its_newest_words() {
        let mut check = TypingCheck::default();
        assert!(!check.on && check.grammar);
        assert!(check.add("Karthik"));
        assert!(!check.add(" Karthik "));
        assert!(!check.add("  "));
        for n in 0..KNOWN_WORDS {
            check.add(&format!("w{n}"));
        }
        assert_eq!(check.words.len(), KNOWN_WORDS);
        assert!(!check.words.contains(&"Karthik".to_owned()));
    }

    #[test]
    fn what_was_read_is_never_printed() {
        let mut memory = on();
        memory.prompt = "secret".into();
        memory.learn("A secret text of at least six words.");
        let issue = TextIssue {
            kind: IssueKind::Spelling,
            from: 0,
            length: 6,
            suggestions: vec!["secret".into()],
            note: None,
        };
        let request = RewriteRequest {
            action: RewriteAction::Own,
            instruction: "secret".into(),
            language: String::new(),
        };
        let shown = format!("{memory:?} {:?} {issue:?} {request:?}", memory.notes);
        assert!(!shown.contains("secret"), "{shown}");
    }
}
