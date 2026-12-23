//! Some models stretch a word until the next one begins, which hides the pause
//! in between. The silences heard in the recording give it back.

use md_types::{Span, SpeechSegment};

/// The silences between stretches of speech, in the same times.
pub fn silences(speech: &[Span]) -> Vec<Span> {
    speech
        .windows(2)
        .filter(|s| s[1].start_ms > s[0].end_ms)
        .map(|s| Span {
            start_ms: s[0].end_ms,
            end_ms: s[1].start_ms,
        })
        .collect()
}

/// Ends or begins words at the silences they were stretched over. `from_ms` is
/// where the segment's own times begin.
pub fn restore(mut segment: SpeechSegment, silences: &[Span], from_ms: i64) -> SpeechSegment {
    for word in &mut segment.words {
        for silence in silences {
            let (start, end) = (silence.start_ms - from_ms, silence.end_ms - from_ms);
            let before = start - word.start_ms;
            let after = word.end_ms - end;
            if word.end_ms <= start || word.start_ms >= end || before.max(after) <= 0 {
                // Elsewhere, or wholly in the silence: nothing says where it
                // belongs.
                continue;
            }
            if before >= after {
                word.end_ms = start;
            } else {
                word.start_ms = end;
            }
        }
    }
    segment
}

#[cfg(test)]
mod tests {
    use super::*;
    use md_types::Word;

    fn span(start_ms: i64, end_ms: i64) -> Span {
        Span { start_ms, end_ms }
    }

    fn restored(words: &[(i64, i64)], speech: &[Span], from_ms: i64) -> Vec<(i64, i64)> {
        let segment = SpeechSegment {
            start_ms: words[0].0,
            end_ms: words[words.len() - 1].1,
            text: String::new(),
            language: None,
            confidence: 1.0,
            no_speech_probability: 0.0,
            words: words
                .iter()
                .map(|&(start_ms, end_ms)| Word {
                    start_ms,
                    end_ms,
                    text: " word".into(),
                    probability: 1.0,
                })
                .collect(),
        };
        restore(segment, &silences(speech), from_ms)
            .words
            .iter()
            .map(|w| (w.start_ms, w.end_ms))
            .collect()
    }

    #[test]
    fn a_word_stretched_over_a_pause_ends_where_the_silence_begins() {
        let speech = [span(1_000, 2_000), span(3_000, 4_000)];
        assert_eq!(
            restored(&[(0, 500), (500, 2_000), (2_000, 3_000)], &speech, 1_000),
            [(0, 500), (500, 1_000), (2_000, 3_000)]
        );
        assert_eq!(
            restored(&[(0, 900), (900, 2_800)], &speech, 1_000),
            [(0, 900), (2_000, 2_800)],
            "begun too early"
        );
    }

    #[test]
    fn words_beside_or_inside_a_silence_keep_their_times() {
        let speech = [span(0, 1_000), span(2_000, 3_000)];
        let words = [(0, 1_000), (1_200, 1_500), (2_000, 3_000)];
        assert_eq!(restored(&words, &speech, 0), words);
    }
}
