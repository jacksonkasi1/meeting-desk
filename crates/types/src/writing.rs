//! What is done to dictated words before they are written.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WritingStyle {
    /// None: the words stay the person's own. It was a rewriting style until
    /// 0.10.4, and changed what people meant.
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
    /// Never what is meant (`assistant/faithful.rs`).
    pub fix_grammar: bool,
    /// Writes the words anew in the chosen style, if one is chosen.
    pub rewrite: bool,
    pub style: WritingStyle,
    /// How the text should look, in the person's own words.
    pub own_style: String,
    /// Emoji, tags and commands by their name: "pizza emoji".
    pub symbols: bool,
    /// "Send it" at the end presses Return.
    pub send_by_voice: bool,
    /// Return after every dictation, without a word for it.
    pub auto_send: bool,
    /// Another style where one of these apps is in front.
    pub app_styles: Vec<AppStyle>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppStyle {
    /// Bundle id.
    pub app: String,
    pub name: String,
    pub style: WritingStyle,
}

/// An app that runs now, to choose from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RunningApp {
    /// Bundle id.
    pub app: String,
    pub name: String,
    /// As a data URL.
    pub icon: Option<String>,
}

impl Default for WritingSettings {
    fn default() -> Self {
        Self {
            format: true,
            fix_grammar: true,
            rewrite: true,
            style: WritingStyle::default(),
            own_style: String::new(),
            symbols: true,
            send_by_voice: false,
            auto_send: false,
            app_styles: vec![],
        }
    }
}

/// As it is in the database.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Saved {
    format: Option<bool>,
    fix_grammar: bool,
    rewrite: Option<bool>,
    style: WritingStyle,
    own_style: String,
    symbols: bool,
    send_by_voice: bool,
    auto_send: bool,
    app_styles: Vec<AppStyle>,
}

impl Default for Saved {
    fn default() -> Self {
        Self {
            format: None,
            fix_grammar: true,
            rewrite: None,
            style: WritingStyle::default(),
            own_style: String::new(),
            symbols: true,
            send_by_voice: false,
            auto_send: false,
            app_styles: vec![],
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
            rewrite: saved.rewrite.unwrap_or(true),
            // Until 0.10.4 it was "restyle", and on before anybody chose that.
            // Everybody begins with their own words once.
            style: saved
                .rewrite
                .map_or(WritingStyle::Polished, |_| saved.style),
            own_style: saved.own_style,
            symbols: saved.symbols,
            send_by_voice: saved.send_by_voice,
            auto_send: saved.auto_send,
            app_styles: saved.app_styles,
        }
    }
}

impl WritingSettings {
    /// A style of one's own that was never described changes nothing.
    pub fn has_style(&self) -> bool {
        self.rewrite
            && match self.style {
                WritingStyle::Polished => false,
                WritingStyle::Own => !self.own_style.trim().is_empty(),
                _ => true,
            }
    }

    /// As they are for this app. Its own style only has a place where words
    /// are put into a style at all.
    pub fn for_app(mut self, app: Option<&str>) -> Self {
        let own = self.app_styles.iter().find(|s| Some(&*s.app) == app);
        if let Some(own) = own {
            self.style = own.style;
        }
        self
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
        let old = r#"{"fixGrammar": false, "restyle": true, "style": "professional", "ownStyle": "Short"}"#;
        let old = read(old);
        assert!(old.format && old.fix_grammar && !old.has_style());
        assert_eq!(old.own_style, "Short");
        let off = WritingSettings {
            format: false,
            fix_grammar: false,
            rewrite: false,
            ..Default::default()
        };
        assert_eq!(read(&serde_json::to_string(&off).unwrap()), off);
    }

    #[test]
    fn an_app_has_its_own_style() {
        let settings = WritingSettings {
            app_styles: vec![AppStyle {
                app: "com.example.chat".into(),
                name: "Chat".into(),
                style: WritingStyle::Casual,
            }],
            ..Default::default()
        };
        let style = |app| settings.clone().for_app(app).style;
        assert_eq!(style(Some("com.example.chat")), WritingStyle::Casual);
        assert_eq!(style(Some("com.example.mail")), WritingStyle::Polished);
        assert_eq!(style(None), WritingStyle::Polished);
        assert!(!settings.has_style(), "own words, unless a person chooses");
        assert!(settings
            .clone()
            .for_app(Some("com.example.chat"))
            .has_style());
        let off = WritingSettings {
            rewrite: false,
            ..settings.clone()
        };
        assert!(!off.for_app(Some("com.example.chat")).has_style());
        let json = serde_json::to_string(&settings).unwrap();
        assert_eq!(
            serde_json::from_str::<WritingSettings>(&json).unwrap(),
            settings
        );
    }
}
