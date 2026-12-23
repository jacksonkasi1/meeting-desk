//! Joins whisper tokens into words. A token is a run of bytes, not of
//! characters: one Hindi or Tamil letter is often split across tokens, and
//! some languages have no spaces between words.

use md_types::Word;

pub struct Token {
    pub bytes: Vec<u8>,
    pub start_ms: i64,
    pub end_ms: i64,
    pub probability: f32,
}

/// Whole characters with the timing of every token that contributed to them.
struct Unit {
    text: String,
    start_ms: i64,
    end_ms: i64,
    probability_sum: f32,
    tokens: u32,
}

/// Writing systems without spaces between words. Each character or token
/// becomes a word.
fn unspaced(language: &str) -> bool {
    matches!(
        language,
        "zh" | "yue" | "ja" | "th" | "lo" | "my" | "km" | "bo"
    )
}

pub fn merge(tokens: &[Token], language: &str) -> Vec<Word> {
    let unspaced = unspaced(language);
    let mut words: Vec<Unit> = Vec::new();
    for unit in units(tokens) {
        match words.last_mut() {
            Some(word) if joins(word, &unit, unspaced) => append(word, unit),
            _ => words.push(unit),
        }
    }
    words
        .into_iter()
        .filter(|w| !w.text.trim().is_empty())
        .map(|w| Word {
            start_ms: w.start_ms,
            end_ms: w.end_ms.max(w.start_ms),
            probability: (w.probability_sum / w.tokens as f32).clamp(0.0, 1.0),
            text: w.text,
        })
        .collect()
}

fn units(tokens: &[Token]) -> Vec<Unit> {
    let mut units: Vec<Unit> = Vec::new();
    let mut pending: Vec<u8> = Vec::new();
    let mut open: Option<Unit> = None;
    for token in tokens {
        pending.extend_from_slice(&token.bytes);
        let unit = open.get_or_insert(Unit {
            text: String::new(),
            start_ms: token.start_ms,
            end_ms: token.end_ms,
            probability_sum: 0.0,
            tokens: 0,
        });
        unit.end_ms = unit.end_ms.max(token.end_ms);
        unit.probability_sum += token.probability;
        unit.tokens += 1;
        // Stay open only while the bytes could still become a character.
        let waiting = std::str::from_utf8(&pending).is_err_and(|e| e.error_len().is_none());
        if !waiting {
            units.extend(open.take().map(|unit| close(unit, &mut pending)));
        }
    }
    units.extend(open.take().map(|unit| close(unit, &mut pending)));
    units.retain(|unit| !unit.text.is_empty());
    units
}

/// Bytes that are not valid text are dropped: a replacement character would
/// look like something that was said.
fn close(mut unit: Unit, pending: &mut Vec<u8>) -> Unit {
    unit.text = String::from_utf8_lossy(pending).replace('\u{FFFD}', "");
    pending.clear();
    unit
}

fn joins(word: &Unit, next: &Unit, unspaced: bool) -> bool {
    let Some(first) = next.text.chars().next() else {
        return true;
    };
    if word.text.trim().chars().all(is_opening) || is_closing_only(&next.text) {
        return true;
    }
    if first.is_whitespace() {
        return false;
    }
    if !unspaced {
        return true;
    }
    // Latin words and numbers inside, say, Japanese text; and vowel signs.
    let last = word.text.chars().next_back().unwrap_or(' ');
    (last.is_ascii_alphanumeric() && first.is_ascii_alphanumeric()) || is_combining(first)
}

fn append(word: &mut Unit, next: Unit) {
    // Punctuation is not spoken, so it must not stretch or re-score the word.
    if !is_closing_only(&next.text) {
        if word.text.trim().is_empty() {
            word.start_ms = next.start_ms;
        }
        word.end_ms = word.end_ms.max(next.end_ms);
        word.probability_sum += next.probability_sum;
        word.tokens += next.tokens;
    }
    word.text.push_str(&next.text);
}

fn is_opening(c: char) -> bool {
    "\"'“‘¿¡([{-「『（《".contains(c)
}

fn is_closing_only(text: &str) -> bool {
    let text = text.trim();
    !text.is_empty() && text.chars().all(is_closing)
}

fn is_closing(c: char) -> bool {
    "\"'.,!?:;”’)]}।॥、。，！？：；」』）》…%".contains(c)
}

/// Marks that attach to the letter before them in Thai, Lao, Burmese, Khmer
/// and Tibetan.
fn is_combining(c: char) -> bool {
    matches!(c as u32,
        0x0300..=0x036F | 0x0E31 | 0x0E33..=0x0E3A | 0x0E47..=0x0E4E
        | 0x0EB1 | 0x0EB3..=0x0EBC | 0x0EC8..=0x0ECE | 0x0F71..=0x0F84
        | 0x0F8D..=0x0FBC | 0x102B..=0x103E | 0x17B4..=0x17D3 | 0x3099 | 0x309A)
}

/// Alignment gives only the start of each word. It ends where the next one
/// starts, unless a pause is likely in between: then its length is estimated
/// from the typical word of the segment.
pub fn end_at_next_start(words: &mut [Word], segment_end_ms: i64) {
    let ends: Vec<i64> = words
        .iter()
        .skip(1)
        .map(|w| w.start_ms)
        .chain([segment_end_ms])
        .collect();
    let mut rates: Vec<i64> = words
        .iter()
        .zip(&ends)
        .map(|(w, end)| (end - w.start_ms).max(0) / w.text.trim().chars().count().max(1) as i64)
        .collect();
    rates.sort_unstable();
    let typical = rates
        .get(rates.len() / 2)
        .copied()
        .unwrap_or(0)
        .clamp(40, 200);
    for (word, end) in words.iter_mut().zip(ends) {
        let letters = word.text.trim().chars().count() as i64;
        let longest = (typical * letters * 2).max(200);
        word.end_ms = end.min(word.start_ms + longest);
    }
}

/// Makes times ordered, inside the audio, and never negative in length.
pub fn tidy(words: &mut [Word], limit_ms: i64) {
    let mut earliest = 0;
    for word in words {
        word.start_ms = word.start_ms.clamp(earliest, limit_ms);
        word.end_ms = word.end_ms.clamp(word.start_ms, limit_ms);
        earliest = word.start_ms;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tokens(parts: &[&[u8]]) -> Vec<Token> {
        parts
            .iter()
            .enumerate()
            .map(|(i, bytes)| Token {
                bytes: bytes.to_vec(),
                start_ms: i as i64 * 100,
                end_ms: i as i64 * 100 + 100,
                probability: 0.5,
            })
            .collect()
    }

    fn texts(words: &[Word]) -> Vec<&str> {
        words.iter().map(|w| w.text.as_str()).collect()
    }

    #[test]
    fn joins_pieces_and_punctuation() {
        let words = merge(
            &tokens(&[b" Meet", b"ing", b" desk", b".", b" (", b"yes", b")"]),
            "en",
        );
        assert_eq!(texts(&words), [" Meeting", " desk.", " (yes)"]);
        assert_eq!((words[0].start_ms, words[0].end_ms), (0, 200));
        assert_eq!(
            (words[1].start_ms, words[1].end_ms),
            (200, 300),
            "full stop adds no time"
        );
    }

    #[test]
    fn contractions_stay_whole() {
        assert_eq!(
            texts(&merge(&tokens(&[b" don", b"'t", b" go"]), "en")),
            [" don't", " go"]
        );
    }

    #[test]
    fn hindi_and_tamil_letters_split_across_tokens() {
        for (language, text) in [("hi", " नमस्ते दुनिया"), ("ta", " வணக்கம் உலகம்")]
        {
            for size in 1..=5 {
                let parts: Vec<&[u8]> = text.as_bytes().chunks(size).collect();
                let words = merge(&tokens(&parts), language);
                let joined: String = words.iter().map(|w| w.text.as_str()).collect();
                assert_eq!(joined, text, "{language} {size}");
                if size == 1 {
                    assert_eq!(words.len(), 2, "{language}");
                }
            }
        }
    }

    #[test]
    fn languages_without_spaces_split_by_character() {
        let parts = ["今日", "は", "Z", "oom", "会議", "。"].map(str::as_bytes);
        assert_eq!(
            texts(&merge(&tokens(&parts), "ja")),
            ["今日", "は", "Zoom", "会議。"]
        );
        let parts = ["ก", "ำ", "ล"].map(str::as_bytes);
        assert_eq!(texts(&merge(&tokens(&parts), "th")), ["กำ", "ล"]);
    }

    #[test]
    fn broken_bytes_are_dropped_not_shown() {
        let words = merge(&tokens(&[b" ok", &[0xE0, 0xA4], b" fine", &[0xFF]]), "hi");
        assert_eq!(texts(&words), [" ok", " fine"]);
    }

    #[test]
    fn tidy_orders_and_bounds_times() {
        let word = |s, e| Word {
            start_ms: s,
            end_ms: e,
            text: "a".into(),
            probability: 1.0,
        };
        let mut words = vec![word(-5, 50), word(40, 20), word(30, 5000)];
        tidy(&mut words, 1000);
        let times: Vec<_> = words.iter().map(|w| (w.start_ms, w.end_ms)).collect();
        assert_eq!(times, [(0, 50), (40, 40), (40, 1000)]);
    }
}
