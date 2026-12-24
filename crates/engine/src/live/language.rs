//! Which language a live line is in, and which model writes it.

use crate::languages;
use crate::reader::samples_to_ms;
use md_types::*;

/// Works out the language once per line. A short or unclear one is taken to
/// be in the language heard before: people rarely change it in mid-meeting,
/// and a wrong guess turns plain words into nonsense.
#[derive(Default)]
pub struct Languages {
    chosen: Option<String>,
    candidates: Vec<String>,
    /// Names the models may expect.
    pub hints: Vec<String>,
    pub line: Option<String>,
    before: Option<String>,
    /// What each line sounded like, how sure that was, and its length.
    heard: Vec<(String, f32, i64)>,
}

impl Languages {
    pub fn new(chosen: Option<String>, candidates: Vec<String>) -> Self {
        Self {
            chosen,
            candidates,
            ..Self::default()
        }
    }

    pub fn options(&self) -> TranscribeOptions {
        TranscribeOptions {
            language: self.chosen.clone(),
            candidate_languages: self.candidates.clone(),
            draft: false,
            hints: self.hints.clone(),
        }
    }

    pub fn of_line(
        &mut self,
        pcm: &[i16],
        speech: &mut dyn SpeechToTextProvider,
        cancel: &CancelToken,
    ) -> Result<TranscribeOptions> {
        let mut options = self.options();
        if options.language.is_some() {
            return Ok(options);
        }
        if self.line.is_none() {
            let span = Span {
                start_ms: 0,
                end_ms: samples_to_ms(pcm.len()),
            };
            let found = speech.detect_language(pcm, &self.candidates, cancel)?;
            let Some(sure) = languages::certain(&[span], &found) else {
                options.language = self.before.clone().or(found.map(|f| f.0));
                return Ok(options);
            };
            self.line = Some(self.settle(sure, &found, span.end_ms, |among| {
                speech.detect_language(pcm, among, cancel)
            })?);
            self.before = self.line.clone();
        }
        options.language = self.line.clone();
        Ok(options)
    }

    /// One line can sound like a language nobody speaks here. Then the likely
    /// one among those spoken so far is taken.
    fn settle(
        &mut self,
        sure: &str,
        found: &Option<(String, f32)>,
        ms: i64,
        detect: impl FnOnce(&[String]) -> Result<Option<(String, f32)>>,
    ) -> Result<String> {
        let probability = found.as_ref().map_or(0.0, |f| f.1);
        self.heard.push((sure.to_owned(), probability, ms));
        let heard: Vec<(&str, f32, i64)> = self
            .heard
            .iter()
            .map(|(l, p, ms)| (l.as_str(), *p, *ms))
            .collect();
        let settled = languages::spoken(&heard).settle(Some(sure), detect)?;
        Ok(settled.map_or_else(|| sure.to_owned(), |f| f.0))
    }
}

/// The chosen model if it is quick enough. Otherwise a quick one that is
/// installed and knows every language that may be spoken: live words matter
/// only while they are current, and the chosen model still makes the final
/// transcript. When any language may be spoken, the chosen model stays,
/// because most quick ones write nonsense for languages they do not know.
pub fn quickest(chosen: &str, installed: &[ModelDescriptor], languages: &[String]) -> String {
    let knows = |m: &&ModelDescriptor| {
        !languages.is_empty()
            && languages
                .iter()
                .all(|l| languages::check(m, Some(l)).is_ok())
    };
    if installed.iter().any(|m| m.id == chosen && m.live) {
        return chosen.to_owned();
    }
    installed
        .iter()
        .filter(|m| m.live)
        .filter(knows)
        .max_by_key(|m| m.speed)
        .map_or_else(|| chosen.to_owned(), |m| m.id.clone())
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_quick_installed_model_shows_the_words() {
        let model = |id: &str, live, languages: &[&str]| ModelDescriptor {
            id: id.into(),
            name: id.into(),
            version: String::new(),
            purpose: ModelPurpose::SpeechToText,
            runtime: String::new(),
            languages: languages.iter().map(|l| l.to_string()).collect(),
            platforms: vec![],
            memory_bytes: 0,
            gpu: true,
            word_timestamps: true,
            phrase_by_phrase: false,
            license: String::new(),
            files: vec![],
            bundled: false,
            recommended: false,
            maker: String::new(),
            summary: String::new(),
            speed: None,
            accuracy: Default::default(),
            live,
        };
        let installed = [
            model("big", false, &["multilingual"]),
            model("quick", true, &["en", "hi"]),
            model("english", true, &["en"]),
        ];
        let live = |chosen, languages: &[&str]| {
            let languages: Vec<_> = languages.iter().map(|l| l.to_string()).collect();
            quickest(chosen, &installed, &languages)
        };
        assert_eq!(live("big", &["hi"]), "quick");
        assert_eq!(live("big", &["en", "hi"]), "quick");
        assert_eq!(live("big", &["en", "ta"]), "big");
        assert_eq!(live("big", &[]), "big", "anything may be spoken");
        assert_eq!(live("english", &["en"]), "english");
    }
}
