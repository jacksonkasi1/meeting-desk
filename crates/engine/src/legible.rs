//! Removes what no reader could use: broken characters, and letters of a
//! script that the language of the sentence is never written in.

use crate::live::kept;
use crate::voice;
use md_types::{SpeechSegment, Word};

/// More foreign letters than this and the whole sentence is invented.
const FOREIGN_SHARE: f32 = 0.3;

/// The script of a letter, by its block. Zero for Latin and for signs, which
/// may stand in any sentence.
fn script(c: char) -> u32 {
    match c as u32 {
        0..=0x36F | 0x1E00..=0x1EFF => 0,
        // One block of 128 for each script of India and Sri Lanka.
        v @ 0x900..=0xDFF => v / 0x80,
        v @ (0x370..=0x52F | 0x530..=0x8FF | 0xE00..=0x1FFF) => 0x100 + v / 0x100,
        // Japanese mixes these with Chinese characters.
        0x3040..=0x30FF | 0x31F0..=0x31FF | 0x3400..=0x9FFF | 0xF900..=0xFAFF => 0x1000,
        0xAC00..=0xD7AF => 0x1001,
        _ => 0,
    }
}

fn is_letter(c: char) -> bool {
    c.is_alphanumeric() || script(c) != 0
}

/// The script most letters are written in, apart from Latin.
fn main_script(text: &str) -> u32 {
    let mut counts: Vec<(u32, usize)> = Vec::new();
    for s in text.chars().map(script).filter(|s| *s != 0) {
        match counts.iter_mut().find(|c| c.0 == s) {
            Some(c) => c.1 += 1,
            None => counts.push((s, 1)),
        }
    }
    counts.into_iter().max_by_key(|c| c.1).map_or(0, |c| c.0)
}

/// The usual script of the languages this matters for most.
fn expected(language: Option<&str>, text: &str) -> u32 {
    let sample = match language {
        Some("en" | "de" | "fr" | "es" | "it" | "pt" | "nl" | "no" | "sv" | "da") => return 0,
        Some("hi" | "mr" | "ne" | "sa") => 'अ',
        Some("ta") => 'அ',
        Some("te") => 'అ',
        Some("kn") => 'ಅ',
        Some("ml") => 'അ',
        Some("bn") => 'অ',
        Some("gu") => 'અ',
        Some("pa") => 'ਅ',
        _ => return main_script(text),
    };
    script(sample)
}

/// What `model` wrote, as a reader should see it. An online service writes a
/// sentence that mixes Tamil, Hindi and English in the letters of each, which
/// is right and stays.
pub fn readable(said: Vec<SpeechSegment>, model: &str) -> Vec<SpeechSegment> {
    if !voice::is_online(model) {
        return said.into_iter().filter_map(keep).collect();
    }
    let tell = |mut s: SpeechSegment| {
        s.language = s
            .language
            .or_else(|| kept::language(&s.text).map(Into::into));
        s
    };
    said.into_iter().map(tell).collect()
}

/// The segment without illegible words, or None if little else is left.
fn keep(mut s: SpeechSegment) -> Option<SpeechSegment> {
    let own = expected(s.language.as_deref(), &s.text);
    let foreign =
        |c: char| c == char::REPLACEMENT_CHARACTER || !matches!(script(c), x if x == 0 || x == own);
    let bad = s.text.chars().filter(|c| foreign(*c)).count();
    if bad == 0 {
        // A lone full stop is all a model writes for some noises.
        return s.text.chars().any(is_letter).then_some(s);
    }
    let letters = s.text.chars().filter(|c| is_letter(*c)).count();
    if bad as f32 > FOREIGN_SHARE * letters as f32 {
        return None;
    }
    let fine = |word: &str| !word.contains(foreign);
    s.text = if s.words.is_empty() {
        let words: Vec<&str> = s.text.split_whitespace().filter(|w| fine(w)).collect();
        words.join(" ")
    } else {
        s.words.retain(|w: &Word| fine(&w.text));
        s.words.iter().map(|w| w.text.as_str()).collect()
    };
    s.text.chars().any(is_letter).then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kept(language: &str, text: &str) -> Option<String> {
        let segment = SpeechSegment {
            start_ms: 0,
            end_ms: 1000,
            text: text.into(),
            language: Some(language.into()),
            words: vec![],
            no_speech_probability: 0.0,
            confidence: 0.5,
        };
        keep(segment).map(|s| s.text)
    }

    #[test]
    fn mixed_tamil_and_english_stays_as_it_is() {
        for text in [
            "இந்த password-ஐ reset பண்ணிட்டு, 2 முறை!",
            "Yes, I will check that.",
            "हमें loan approval की पूरी report चाहिए।",
        ] {
            let language = if text.contains('ह') { "hi" } else { "ta" };
            assert_eq!(kept(language, text).as_deref(), Some(text));
        }
        assert_eq!(kept("ja", "私はカメラ").as_deref(), Some("私はカメラ"));
        assert_eq!(kept("ru", "Привет").as_deref(), Some("Привет"));
    }

    #[test]
    fn words_in_other_scripts_are_removed() {
        assert_eq!(
            kept("ta", "சரி நீங்கள் செய்யுங்கள் கイன்ன பிறகு பார்க்கலாம்").as_deref(),
            Some("சரி நீங்கள் செய்யுங்கள் பிறகு பார்க்கலாம்")
        );
        assert_eq!(
            kept("en", "544 credits \u{FFFD}").as_deref(),
            Some("544 credits")
        );
        assert_eq!(kept("en", " . "), None);
        assert_eq!(kept("ta", "ਅ lys ਹਿਮਾ"), None);
        assert_eq!(kept("en", "ྭੇ っ\u{FFFD}"), None);
    }

    #[test]
    fn words_with_times_are_kept_in_step() {
        let word = |text: &str| Word {
            start_ms: 0,
            end_ms: 1,
            text: text.into(),
            probability: 0.9,
        };
        let segment = SpeechSegment {
            start_ms: 0,
            end_ms: 1000,
            text: " we will meet tomorrow 기".into(),
            language: Some("en".into()),
            words: [" we", " will", " meet", " tomorrow", " 기"]
                .map(word)
                .into(),
            no_speech_probability: 0.0,
            confidence: 0.5,
        };
        let kept = keep(segment).unwrap();
        assert_eq!(kept.text, " we will meet tomorrow");
        assert_eq!(kept.words.len(), 4);
    }
}
