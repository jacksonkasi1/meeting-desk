//! Turns the engine's words into the application's, which keep the spaces and
//! punctuation between them so that joining them gives the text again.

use md_types::Word;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Said {
    pub text: String,
    pub words: Vec<Timed>,
}

#[derive(Deserialize)]
pub struct Timed {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub sure: f32,
}

/// `limit` is the length of the sound in milliseconds.
pub fn spell(said: &Said, limit: i64) -> Vec<Word> {
    let ms = |seconds: f64| ((seconds * 1000.0).round() as i64).clamp(0, limit);
    let mut from = 0;
    let mut words: Vec<Word> = Vec::with_capacity(said.words.len());
    for word in &said.words {
        let rest = &said.text[from..];
        let text = match rest.find(&word.text) {
            // Far away means that this word is spelled differently here.
            Some(at) if at <= 8 => {
                let end = at + word.text.len();
                from += end;
                rest[..end].to_owned()
            }
            _ => format!(" {}", word.text),
        };
        let start_ms = ms(word.start);
        words.push(Word {
            start_ms,
            end_ms: ms(word.end).max(start_ms),
            text,
            probability: if word.sure.is_finite() {
                word.sure.clamp(0.0, 1.0)
            } else {
                0.5
            },
        });
    }
    if let Some(first) = words.first_mut() {
        first.text = first.text.trim_start().to_owned();
    }
    words
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, words: &[&str]) -> Said {
        let words = words.iter().enumerate().map(|(i, w)| Timed {
            text: (*w).into(),
            start: i as f64,
            end: i as f64 + 0.5,
            sure: f32::NAN,
        });
        Said {
            text: text.into(),
            words: words.collect(),
        }
    }

    #[test]
    fn joined_words_are_the_text() {
        for (text, words) in [
            ("Good morning, all.", vec!["Good", "morning,", "all."]),
            ("今日は、会議です。", vec!["今日は、", "会議", "です。"]),
        ] {
            let spelled = spell(&said(text, &words), 2_200);
            assert_eq!(
                spelled.iter().map(|w| w.text.as_str()).collect::<String>(),
                text
            );
            assert_eq!((spelled[2].start_ms, spelled[2].end_ms), (2_000, 2_200));
            assert_eq!(spelled[0].probability, 0.5);
        }
    }

    #[test]
    fn a_word_that_is_spelled_differently_is_kept() {
        let spelled = spell(&said("Ten to twenty", &["10", "to", "twenty"]), 9_000);
        let texts: Vec<_> = spelled.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["10", "Ten to", " twenty"]);
    }
}
