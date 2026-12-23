//! From the library's rows of text, words and tokens to ours.

use crate::script;
use md_types::{SpeechSegment, Word};
use transcribe_cpp::{Token, Transcript};

/// Used when a model does not say how sure it is of anything.
const UNKNOWN_CONFIDENCE: f32 = 0.5;

/// How sure a model is of English words that were English, and how far that
/// may be below its reading in Hindi letters. Measured: English 0.916 and up,
/// at most 0.04 below; Hindi read as English at least 0.06 below, with words
/// missing, or empty.
const SURE: f32 = 0.9;
/// Enough right after another English sentence.
const SURE_AGAIN: f32 = 0.8;
const BELOW_HINDI: f32 = 0.05;
/// How much is left of the sureness of words in a language nobody speaks.
const MISHEARD: f32 = 0.3;

fn in_devanagari(c: char) -> bool {
    ('\u{900}'..='\u{97F}').contains(&c)
}

pub fn is_devanagari(text: &str) -> bool {
    let letters = || text.chars().filter(|c| c.is_alphabetic());
    let hindi = letters().filter(|c| in_devanagari(*c));
    2 * hindi.count() > letters().count()
}

/// Compares the same sound read as English and as Hindi. English has to
/// account for the words, because a model may leave out what it cannot read.
pub fn is_really_english(english: &Transcript, hindi: &Transcript, english_before: bool) -> bool {
    let needed = if english_before { SURE_AGAIN } else { SURE };
    let words = |t: &Transcript| t.text.split_whitespace().count();
    words(english) > 0
        && !english.text.contains(in_devanagari)
        && 4 * words(english) >= 3 * words(hindi)
        && sureness(&english.tokens).is_some_and(|sure| {
            sure >= needed && sureness(&hindi.tokens).is_none_or(|h| sure >= h - BELOW_HINDI)
        })
}

/// Whether two readings agree on most words, whatever their punctuation.
pub fn same_words(a: &str, b: &str) -> bool {
    let words = |text: &str| -> Vec<String> {
        text.split_whitespace()
            .map(|w| {
                w.chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect::<String>()
            })
            .map(|w| w.to_lowercase())
            .filter(|w| !w.is_empty())
            .collect()
    };
    let (a, mut b) = (words(a), words(b));
    let longer = a.len().max(b.len());
    let mut shared = 0;
    for word in &a {
        if let Some(at) = b.iter().position(|other| other == word) {
            b.swap_remove(at);
            shared += 1;
        }
    }
    longer > 0 && 4 * shared >= 3 * longer
}

/// Names each segment by the letters it is written in, and divides one that
/// changes from one script of India to another. `likely` languages settle
/// scripts that several share. Any other language was misheard, so it counts
/// as unsure and is shown as something to check.
pub fn name_by_script(found: Vec<SpeechSegment>, likely: &[String]) -> Vec<SpeechSegment> {
    let mut out = Vec::with_capacity(found.len());
    for segment in found.into_iter().flat_map(by_script) {
        let language = script::main(&segment.text).map(|script| {
            let said = segment.language.iter().chain(likely);
            script::language(script, said.map(String::as_str))
        });
        let misheard = |l: &String| !likely.is_empty() && !likely.contains(l);
        let sure = if language.as_ref().is_some_and(misheard) {
            MISHEARD
        } else {
            1.0
        };
        let mut words = segment.words;
        words.iter_mut().for_each(|w| w.probability *= sure);
        out.push(SpeechSegment {
            language: language.or(segment.language),
            confidence: segment.confidence * sure,
            words,
            ..segment
        });
    }
    out
}

/// English words stay with the sentence they stand in.
fn by_script(segment: SpeechSegment) -> Vec<SpeechSegment> {
    let mut starts = vec![0];
    let mut current = None;
    for (i, word) in segment.words.iter().enumerate() {
        let own = script::main(&word.text);
        if own.is_some() && current.is_some() && own != current {
            starts.push(i);
        }
        current = own.or(current);
    }
    if starts.len() == 1 {
        return vec![segment];
    }
    starts.push(segment.words.len());
    let part = |range: &[usize]| {
        let words = segment.words[range[0]..range[1]].to_vec();
        SpeechSegment {
            start_ms: words[0].start_ms,
            end_ms: words[words.len() - 1].end_ms,
            text: words.iter().map(|w| w.text.as_str()).collect(),
            confidence: words.iter().map(|w| w.probability).sum::<f32>() / words.len() as f32,
            words,
            ..segment.clone()
        }
    };
    starts.windows(2).map(part).collect()
}

pub fn segments(
    mut found: Transcript,
    language: Option<String>,
    length_ms: i64,
    lag_ms: i64,
) -> Vec<SpeechSegment> {
    for word in &mut found.words {
        word.t0_ms -= lag_ms;
        word.t1_ms -= lag_ms;
    }
    let rows: Vec<(String, i64, i64, usize, usize)> = if found.segments.is_empty() {
        vec![(found.text.clone(), 0, 0, 0, found.words.len())]
    } else {
        found
            .segments
            .iter()
            .map(|s| {
                let first = s.first_word.max(0) as usize;
                let end = first + s.n_words.max(0) as usize;
                (s.text.clone(), s.t0_ms, s.t1_ms, first, end)
            })
            .collect()
    };
    let overall = sureness(&found.tokens);
    let mut out = Vec::new();
    for (text, start, end, first, last) in rows {
        if text.trim().is_empty() {
            continue;
        }
        let last = last.min(found.words.len());
        let words = &found.words[first.min(last)..last];
        let words = spell(&text, words, &found.tokens, length_ms);
        // Models without times return one row for the whole window.
        let end = if end > start { end } else { length_ms };
        let start = words.first().map_or(start, |w| w.start_ms);
        let end = words.last().map_or(end, |w| w.end_ms);
        let own = words.iter().map(|w| w.probability).sum::<f32>() / words.len() as f32;
        out.push(SpeechSegment {
            start_ms: start.clamp(0, length_ms),
            end_ms: end.clamp(start.clamp(0, length_ms), length_ms),
            language: language.clone(),
            no_speech_probability: 0.0,
            confidence: if words.is_empty() {
                overall.unwrap_or(UNKNOWN_CONFIDENCE)
            } else {
                own
            },
            words,
            text,
        });
    }
    out
}

/// Gives every word its spaces and punctuation from the full text, so that
/// the words joined together are the text. No words at all if they differ.
fn spell(text: &str, rows: &[transcribe_cpp::Word], tokens: &[Token], length_ms: i64) -> Vec<Word> {
    let mut words: Vec<Word> = Vec::with_capacity(rows.len());
    let mut at = 0;
    for row in rows {
        let bare = row.text.trim();
        if bare.is_empty() {
            continue;
        }
        let Some(found) = text[at..].find(bare) else {
            return vec![];
        };
        let end = at + found + bare.len();
        let first = row.first_token.max(0) as usize;
        let own = tokens.get(first..first + row.n_tokens.max(0) as usize);
        let start_ms = row.t0_ms.clamp(0, length_ms);
        words.push(Word {
            start_ms,
            end_ms: row.t1_ms.clamp(start_ms, length_ms),
            text: text[at..end].into(),
            probability: own.and_then(sureness).unwrap_or(UNKNOWN_CONFIDENCE),
        });
        at = end;
    }
    if let Some(last) = words.last_mut() {
        last.text.push_str(&text[at..]);
    }
    words
}

fn sureness(tokens: &[Token]) -> Option<f32> {
    let known: Vec<f32> = tokens
        .iter()
        .map(|t| t.p)
        .filter(|p| p.is_finite())
        .collect();
    let mean = known.iter().sum::<f32>() / known.len() as f32;
    (!known.is_empty()).then_some(mean.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use transcribe_cpp::Segment;

    fn row(text: &str, t0_ms: i64, first_token: i32) -> transcribe_cpp::Word {
        transcribe_cpp::Word {
            t0_ms,
            t1_ms: t0_ms + 300,
            first_token,
            n_tokens: 1,
            text: text.into(),
            ..Default::default()
        }
    }

    fn token(p: f32) -> Token {
        Token {
            p,
            ..Default::default()
        }
    }

    #[test]
    fn words_keep_spaces_and_punctuation() {
        let found = Transcript {
            text: "Hello, big world.".into(),
            words: vec![
                row("Hello", 100, 0),
                row("big", 500, 1),
                row(" world.", 900, 2),
            ],
            tokens: vec![token(0.9), token(f32::NAN), token(0.7)],
            ..Default::default()
        };
        let out = segments(found, Some("en".into()), 1000, 50);
        assert_eq!(out.len(), 1);
        let texts: Vec<&str> = out[0].words.iter().map(|w| w.text.as_str()).collect();
        assert_eq!(texts, ["Hello", ", big", " world."]);
        assert_eq!((out[0].start_ms, out[0].end_ms), (50, 1000));
        assert_eq!(out[0].words[1].probability, UNKNOWN_CONFIDENCE);
        assert!(out[0].confidence.is_finite());
    }

    #[test]
    fn text_without_times_covers_the_window() {
        let found = Transcript {
            text: "नमस्ते".into(),
            segments: vec![Segment {
                text: "नमस्ते".into(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = segments(found, None, 2000, 0);
        assert_eq!((out[0].start_ms, out[0].end_ms), (0, 2000));
        assert!(out[0].words.is_empty());
        assert!(segments(Transcript::default(), None, 2000, 0).is_empty());
    }

    #[test]
    fn english_in_hindi_letters_is_recognised_as_english() {
        let read = |text: &str, p: f32| Transcript {
            text: text.into(),
            tokens: vec![Token {
                p,
                ..Default::default()
            }],
            ..Default::default()
        };
        let accented = read("कैन यू हियर मी", 0.97);
        assert!(is_devanagari(&accented.text));
        assert!(!is_devanagari("Can you hear me?"));
        assert!(is_really_english(
            &read("Can you hear me?", 0.98),
            &accented,
            false
        ));

        let hindi = read("ठीक है, हम अगले सोमवार को फिर से मिलेंगे।", 0.98);
        assert!(!is_really_english(&read("", f32::NAN), &hindi, true));
        assert!(!is_really_english(
            &read("Grahkon Shicaetho", 0.95),
            &hindi,
            true
        ));
        let unsure = read("a b c d e f g h i", 0.75);
        assert!(!is_really_english(&unsure, &hindi, true));
        let close = read("n kripya much sham to report begin", 0.926);
        let polite = read("नमस्ते कृपया मुझे आज शाम तक रिपोर्ट भेज दीजिए।", 0.988);
        assert!(!is_really_english(&close, &polite, true));
        let short = read("No no", 0.86);
        assert!(!is_really_english(&short, &read("नो नो", 0.9), false));
        assert!(is_really_english(&short, &read("नो नो", 0.9), true));
        let mixed = read("Yeah project next Friday complete करना है और", 0.95);
        assert!(!is_really_english(&mixed, &hindi, true));
    }

    #[test]
    fn sentences_in_two_scripts_become_two_segments() {
        let words = ["நான்", " mail", " பண்ணிடுறேன்", " okay", " मैं", " करूँगा"];
        let segment = SpeechSegment {
            start_ms: 0,
            end_ms: 600,
            text: words.concat(),
            language: Some("en".into()),
            confidence: 1.0,
            no_speech_probability: 0.0,
            words: (0..)
                .zip(words)
                .map(|(i, text)| Word {
                    start_ms: i * 100,
                    end_ms: i * 100 + 100,
                    text: text.into(),
                    probability: 1.0,
                })
                .collect(),
        };
        let out = name_by_script(vec![segment], &["en".into(), "ta".into()]);
        let seen: Vec<_> = out
            .iter()
            .map(|s| (s.language.as_deref().unwrap(), s.text.trim(), s.start_ms))
            .collect();
        assert_eq!(
            seen,
            [("ta", "நான் mail பண்ணிடுறேன் okay", 0), ("hi", "मैं करूँगा", 400)]
        );
        assert_eq!(out[0].confidence, 1.0);
        assert_eq!(out[1].words[0].probability, MISHEARD, "nobody speaks Hindi");
    }

    #[test]
    fn readings_agree_when_most_words_do() {
        assert!(same_words(
            "Okay, can you hear me now?",
            "okay can you hear me"
        ));
        assert!(!same_words("Bonjour tout le monde", "Bon jour too limon"));
        assert!(!same_words("", ""));
    }
}
