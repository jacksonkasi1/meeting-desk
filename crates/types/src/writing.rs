//! What is done to dictated words before they are written.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WritingStyle {
    #[default]
    Polished,
    Professional,
    Casual,
    Short,
    /// As the person describes it.
    Own,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", default)]
#[ts(export)]
pub struct WritingSettings {
    /// Corrects grammar and spelling, and leaves out "um" and repeated words.
    pub fix_grammar: bool,
    /// Puts the words into the chosen style.
    pub restyle: bool,
    pub style: WritingStyle,
    /// How the text should look, in the person's own words.
    pub own_style: String,
}

impl WritingSettings {
    /// A style of one's own that was never described changes nothing.
    pub fn has_style(&self) -> bool {
        self.restyle && (self.style != WritingStyle::Own || !self.own_style.trim().is_empty())
    }

    pub fn is_on(&self) -> bool {
        self.fix_grammar || self.has_style()
    }
}
