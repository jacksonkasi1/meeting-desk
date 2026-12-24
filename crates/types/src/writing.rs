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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct WritingSettings {
    /// Lists where points were counted, numbers in digits, no "uh". Needs no
    /// model.
    pub format: bool,
    /// Corrects grammar and spelling, and leaves out "um" and repeated words.
    pub fix_grammar: bool,
    /// Puts the words into the chosen style.
    pub restyle: bool,
    pub style: WritingStyle,
    /// How the text should look, in the person's own words.
    pub own_style: String,
}

impl Default for WritingSettings {
    fn default() -> Self {
        Self {
            format: true,
            fix_grammar: true,
            restyle: true,
            style: WritingStyle::default(),
            own_style: String::new(),
        }
    }
}

/// As it is in the database.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    format: Option<bool>,
    fix_grammar: bool,
    restyle: bool,
    style: WritingStyle,
    own_style: String,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            format: None,
            fix_grammar: true,
            restyle: true,
            style: WritingStyle::default(),
            own_style: String::new(),
        }
    }
}

impl<'de> Deserialize<'de> for WritingSettings {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        Saved::deserialize(from).map(Self::from)
    }
}

impl From<Saved> for WritingSettings {
    fn from(saved: Saved) -> Self {
        // 0.4.6 had everything off before anybody chose that.
        let old = saved.format.is_none();
        Self {
            format: saved.format.unwrap_or(true),
            fix_grammar: old || saved.fix_grammar,
            restyle: old || saved.restyle,
            style: saved.style,
            own_style: saved.own_style,
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_is_on_until_a_person_turns_it_off() {
        let read = |json: &str| serde_json::from_str::<WritingSettings>(json).unwrap();
        assert_eq!(read("{}"), WritingSettings::default());
        let old = r#"{"fixGrammar": false, "restyle": false, "style": "own", "ownStyle": "Short"}"#;
        let old = read(old);
        assert!(old.format && old.fix_grammar && old.restyle);
        assert_eq!(old.own_style, "Short");
        let off = WritingSettings {
            format: false,
            fix_grammar: false,
            restyle: false,
            ..Default::default()
        };
        assert_eq!(read(&serde_json::to_string(&off).unwrap()), off);
    }
}
