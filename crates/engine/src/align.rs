//! Joins what was said (words with times) to who was speaking (turns with
//! times). Where the evidence is weak the passage is flagged, never guessed.

use md_types::{ReviewReason, SpeechSegment, Word};

/// A speaker turn on the meeting timeline. `speaker` is None for a voice that
/// was heard but could not be matched to anyone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Turn {
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: Option<usize>,
}

/// A transcript passage before it is saved. Times are on the meeting timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct Passage {
    pub track: u32,
    pub start_ms: i64,
    pub end_ms: i64,
    pub speaker: Option<usize>,
    pub text: String,
    pub language: Option<String>,
    pub review: Vec<ReviewReason>,
    /// Loudness of the passage on its own track, for duplicate detection.
    pub level_db: f32,
}

/// Recognised speech on the meeting timeline.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Heard {
    pub segment: SpeechSegment,
    pub level_db: f32,
}

/// Share of a word a speaker must cover to own it.
const OWNS: f32 = 0.5;
/// Share at which a second speaker makes the word an overlap.
const CONTESTS: f32 = 0.3;
/// Word times are only accurate to a few hundred ms, so a word just outside a
/// turn still belongs to it.
const NEAR_MS: i64 = 400;
const LOW_CONFIDENCE: f32 = 0.45;
const NEW_PASSAGE_GAP_MS: i64 = 1_500;
/// Without speakers, pauses are all there is to divide a conversation by.
const THOUGHT_GAP_MS: i64 = 700;
const SENTENCE_GAP_MS: i64 = 300;
/// Some models hide the pauses, so a passage this long also ends with its
/// sentence.
const THOUGHT_MS: i64 = 8_000;
const LONG_PASSAGE_MS: i64 = 20_000;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Owner {
    speaker: Option<usize>,
    overlap: bool,
    uncertain: bool,
}

pub fn align(track: u32, heard: &[Heard], turns: &[Turn], gaps: &[(i64, i64)]) -> Vec<Passage> {
    let mut out: Vec<Passage> = Vec::new();
    let heard: Vec<&Heard> = heard.iter().filter(|h| !is_noise(&h.segment)).collect();
    let mut next = 0;
    while next < heard.len() {
        let h = heard[next];
        let repeats = loop_length(&heard[next..]);
        next += repeats;
        if repeats > 1 {
            let mut p = whole_segment(track, h, turns);
            p.end_ms = heard[next - 1].segment.end_ms;
            flag(&mut p, ReviewReason::LowConfidence);
            out.push(p);
        } else if h.segment.words.is_empty() {
            out.push(whole_segment(track, h, turns));
        } else {
            for p in by_words(track, h, turns) {
                append(&mut out, p, turns.is_empty());
            }
        }
    }
    for p in &mut out {
        if gaps
            .iter()
            .any(|g| p.start_ms < g.1 + 1_000 && p.end_ms > g.0 - 1_000)
        {
            flag(p, ReviewReason::AudioGap);
        }
    }
    out
}

/// Whisper's own signature for text produced from non-speech.
pub fn is_noise(s: &SpeechSegment) -> bool {
    s.text.trim().is_empty() || (s.no_speech_probability > 0.8 && s.confidence < 0.35)
}

fn by_words(track: u32, h: &Heard, turns: &[Turn]) -> Vec<Passage> {
    let words = &h.segment.words;
    let mut owners = Vec::with_capacity(words.len());
    for w in words {
        let before = owners.last().and_then(|o: &Owner| o.speaker);
        owners.push(owner(w, turns, before));
    }
    smooth(words, &mut owners);

    let mut out: Vec<Passage> = Vec::new();
    let mut from = 0;
    for i in 1..=words.len() {
        if i == words.len()
            || owners[i].speaker != owners[from].speaker
            || (turns.is_empty()
                && new_thought(
                    &words[i - 1].text,
                    words[from].start_ms,
                    words[i - 1].end_ms,
                    words[i].start_ms,
                ))
        {
            out.push(passage(track, h, &words[from..i], &owners[from..i]));
            from = i;
        }
    }
    out
}

fn passage(track: u32, h: &Heard, words: &[Word], owners: &[Owner]) -> Passage {
    let n = words.len() as f32;
    let share = |f: fn(&Owner) -> bool| owners.iter().filter(|o| f(o)).count() as f32 / n;
    let mut p = Passage {
        track,
        start_ms: words[0].start_ms,
        end_ms: words[words.len() - 1].end_ms.max(words[0].start_ms),
        speaker: owners[0].speaker,
        text: words
            .iter()
            .map(|w| w.text.as_str())
            .collect::<String>()
            .trim()
            .to_owned(),
        language: h.segment.language.clone(),
        review: vec![],
        level_db: h.level_db,
    };
    if share(|o| o.overlap) >= 0.2 {
        flag(&mut p, ReviewReason::Overlap);
    }
    if p.speaker.is_none() || share(|o| o.uncertain) >= 0.5 {
        flag(&mut p, ReviewReason::UncertainSpeaker);
    }
    if words.iter().map(|w| w.probability).sum::<f32>() / n < LOW_CONFIDENCE {
        flag(&mut p, ReviewReason::LowConfidence);
    }
    p
}

fn owner(word: &Word, turns: &[Turn], before: Option<usize>) -> Owner {
    let (start, end) = (word.start_ms, word.end_ms.max(word.start_ms + 1));
    // One entry per speaker: a speaker's turns may be split.
    let mut cover: Vec<(Option<usize>, f32)> = Vec::new();
    for t in turns {
        let overlap = end.min(t.end_ms) - start.max(t.start_ms);
        if overlap > 0 {
            let share = overlap as f32 / (end - start) as f32;
            match cover.iter_mut().find(|c| c.0 == t.speaker) {
                Some(c) => c.1 += share,
                None => cover.push((t.speaker, share)),
            }
        }
    }
    cover.sort_by(|a, b| b.1.total_cmp(&a.1));
    let contested = cover.iter().filter(|c| c.1 >= CONTESTS).count() > 1;
    if contested {
        // Continue the sentence already in progress rather than pick a winner
        // on a few milliseconds.
        let kept = cover
            .iter()
            .find(|c| c.1 >= CONTESTS && c.0.is_some() && c.0 == before);
        return Owner {
            speaker: kept.unwrap_or(&cover[0]).0,
            overlap: true,
            uncertain: false,
        };
    }
    if let Some(&(speaker, share)) = cover.first() {
        return Owner {
            speaker,
            overlap: false,
            uncertain: speaker.is_none() || share < OWNS,
        };
    }
    let near = turns
        .iter()
        .map(|t| ((t.start_ms - end).max(start - t.end_ms), t.speaker))
        .min_by_key(|n| n.0);
    match near {
        Some((distance, speaker)) if distance <= NEAR_MS => Owner {
            speaker,
            overlap: false,
            uncertain: true,
        },
        _ => Owner {
            speaker: None,
            overlap: false,
            uncertain: true,
        },
    }
}

/// A very short word attributed to someone else in the middle of a sentence
/// is almost always timing jitter. It is folded back but marked uncertain.
fn smooth(words: &[Word], owners: &mut [Owner]) {
    for i in 1..owners.len().saturating_sub(1) {
        let short = words[i].end_ms - words[i].start_ms < 250;
        let around = owners[i - 1].speaker;
        if short
            && around.is_some()
            && owners[i + 1].speaker == around
            && owners[i].speaker != around
        {
            owners[i] = Owner {
                speaker: around,
                uncertain: true,
                ..owners[i]
            };
        }
    }
}

/// Without word times, a segment has one owner only if one clearly leads.
fn whole_segment(track: u32, h: &Heard, turns: &[Turn]) -> Passage {
    let s = &h.segment;
    let whole = Word {
        start_ms: s.start_ms,
        end_ms: s.end_ms,
        text: s.text.clone(),
        probability: s.confidence,
    };
    let o = owner(&whole, turns, None);
    let mut p = passage(track, h, std::slice::from_ref(&whole), &[o]);
    if o.overlap {
        // Two people in one untimed segment: the owner is unknown.
        p.speaker = None;
        flag(&mut p, ReviewReason::UncertainSpeaker);
    }
    p
}

fn ends_sentence(text: &str) -> bool {
    text.trim_end().ends_with(['.', '?', '!', '।', '…'])
}

/// Whether what starts at `next` begins a passage of its own after `text`,
/// which was said from `start` to `end`.
fn new_thought(text: &str, start: i64, end: i64, next: i64) -> bool {
    let gap = next - end;
    let enough = gap >= SENTENCE_GAP_MS || next - start >= THOUGHT_MS;
    gap >= THOUGHT_GAP_MS || (enough && ends_sentence(text))
}

/// Adds a passage, continuing the previous one when it is the same speaker's
/// sentence.
fn append(out: &mut Vec<Passage>, p: Passage, no_speakers: bool) {
    if let Some(last) = out.last_mut() {
        let ended = ends_sentence(&last.text);
        let gap = p.start_ms - last.end_ms;
        let long = p.end_ms - last.start_ms > LONG_PASSAGE_MS;
        if last.speaker == p.speaker
            && last.language == p.language
            && gap < NEW_PASSAGE_GAP_MS
            && !(no_speakers && new_thought(&last.text, last.start_ms, last.end_ms, p.start_ms))
            && !(ended && long)
            && p.end_ms - last.start_ms < 2 * LONG_PASSAGE_MS
        {
            last.text.push(' ');
            last.text.push_str(&p.text);
            last.end_ms = last.end_ms.max(p.end_ms);
            last.level_db = last.level_db.max(p.level_db);
            for r in p.review {
                flag(last, r);
            }
            return;
        }
    }
    out.push(p);
}

/// Speech models can repeat one line many times back to back over noise. Such
/// a run is kept once and flagged. People repeating themselves with pauses in
/// between are left alone. Returns 1 when there is no loop.
fn loop_length(heard: &[&Heard]) -> usize {
    const LOOP: usize = 4;
    const BACK_TO_BACK_MS: i64 = 500;
    let same = 1 + heard
        .windows(2)
        .take_while(|w| {
            let (a, b) = (&w[0].segment, &w[1].segment);
            a.text.trim() == b.text.trim() && b.start_ms - a.end_ms < BACK_TO_BACK_MS
        })
        .count();
    if same >= LOOP {
        same
    } else {
        1
    }
}

pub fn flag(p: &mut Passage, reason: ReviewReason) {
    if !p.review.contains(&reason) {
        p.review.push(reason);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(words: &[(&str, i64, i64)]) -> Heard {
        let words: Vec<Word> = words
            .iter()
            .map(|&(t, start_ms, end_ms)| Word {
                start_ms,
                end_ms,
                text: format!(" {t}"),
                probability: 0.9,
            })
            .collect();
        Heard {
            segment: SpeechSegment {
                start_ms: words[0].start_ms,
                end_ms: words[words.len() - 1].end_ms,
                text: words.iter().map(|w| w.text.as_str()).collect(),
                language: Some("en".into()),
                words,
                no_speech_probability: 0.0,
                confidence: 0.9,
            },
            level_db: -20.0,
        }
    }

    fn turn(start_ms: i64, end_ms: i64, speaker: usize) -> Turn {
        Turn {
            start_ms,
            end_ms,
            speaker: Some(speaker),
        }
    }

    #[test]
    fn splits_one_recognised_segment_between_speakers() {
        let h = heard(&[
            ("Today?", 0, 500),
            ("Yes,", 700, 1000),
            ("before", 1000, 1400),
            ("four.", 1400, 1800),
        ]);
        let p = align(0, &[h], &[turn(0, 550, 0), turn(650, 1900, 1)], &[]);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].speaker, p[0].text.as_str()), (Some(0), "Today?"));
        assert_eq!(
            (p[1].speaker, p[1].text.as_str()),
            (Some(1), "Yes, before four.")
        );
        assert!(p.iter().all(|p| p.review.is_empty()));
    }

    #[test]
    fn simultaneous_speech_is_flagged() {
        let h = heard(&[("we", 0, 300), ("should", 300, 700), ("wait", 700, 1000)]);
        let p = align(0, &[h], &[turn(0, 1000, 0), turn(300, 1000, 1)], &[]);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].speaker, Some(0));
        assert_eq!(p[0].review, vec![ReviewReason::Overlap]);
    }

    #[test]
    fn speech_without_any_turn_has_no_speaker() {
        let p = align(
            0,
            &[heard(&[("hello", 5000, 5400)])],
            &[turn(0, 1000, 0)],
            &[],
        );
        assert_eq!(p[0].speaker, None);
        assert_eq!(p[0].review, vec![ReviewReason::UncertainSpeaker]);
    }

    #[test]
    fn untimed_segment_with_two_speakers_is_not_guessed() {
        let mut h = heard(&[("a", 0, 1000), ("b", 1000, 2000)]);
        h.segment.words.clear();
        let p = align(0, &[h], &[turn(0, 1000, 0), turn(1000, 2000, 1)], &[]);
        assert_eq!(p[0].speaker, None);
        assert!(p[0].review.contains(&ReviewReason::UncertainSpeaker));
    }

    #[test]
    fn without_speakers_pauses_divide_the_conversation() {
        let h = heard(&[
            ("Ready?", 0, 500),
            ("Yes.", 900, 1200),
            ("Good.", 1300, 1600),
            ("So", 1700, 1900),
            ("um", 2300, 2500),
            ("next", 3300, 3600),
        ]);
        let texts = |turns: &[Turn]| -> Vec<String> {
            let passages = align(0, std::slice::from_ref(&h), turns, &[]);
            passages.into_iter().map(|p| p.text).collect()
        };
        assert_eq!(texts(&[]), ["Ready?", "Yes. Good. So um", "next"]);
        // No pauses at all, as some models report it.
        let steady = heard(&[
            ("One.", 0, 5000),
            ("Two.", 5000, 9000),
            ("Three", 9000, 14_000),
            ("four.", 14_000, 18_000),
            ("Five.", 18_000, 19_000),
        ]);
        let passages = align(0, &[steady], &[], &[]);
        let said: Vec<&str> = passages.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(said, ["One. Two.", "Three four.", "Five."]);

        let one = Turn {
            start_ms: 0,
            end_ms: 4000,
            speaker: Some(0),
        };
        assert_eq!(texts(&[one]).len(), 1, "one person's words stay together");
    }

    #[test]
    fn timing_jitter_does_not_split_a_sentence() {
        let h = heard(&[("I", 0, 300), ("do", 300, 450), ("agree", 450, 900)]);
        let p = align(
            0,
            &[h],
            &[turn(0, 300, 0), turn(300, 450, 1), turn(450, 900, 0)],
            &[],
        );
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].text, "I do agree");
    }

    #[test]
    fn repeated_lines_collapse_and_gaps_are_flagged() {
        let lines = |every: i64| -> Vec<Heard> {
            (0..6)
                .map(|i| heard(&[("Thanks.", i * every, i * every + 400)]))
                .collect()
        };
        let p = align(0, &lines(450), &[turn(0, 40_000, 0)], &[]);
        assert_eq!(
            (p.len(), p[0].text.as_str(), p[0].end_ms),
            (1, "Thanks.", 2650)
        );
        assert_eq!(p[0].review, vec![ReviewReason::LowConfidence]);
        // Said six times over half a minute: all of them are real.
        let p = align(0, &lines(5000), &[turn(0, 40_000, 0)], &[]);
        assert_eq!(p.len(), 6);
        assert!(p.iter().all(|p| p.review.is_empty()));
        let p = align(
            0,
            &[heard(&[("ok", 0, 500)])],
            &[turn(0, 500, 0)],
            &[(600, 2000)],
        );
        assert_eq!(p[0].review, vec![ReviewReason::AudioGap]);
    }

    #[test]
    fn noise_output_is_dropped() {
        let mut h = heard(&[("Thank you.", 0, 500)]);
        h.segment.no_speech_probability = 0.95;
        h.segment.confidence = 0.2;
        assert!(align(0, &[h], &[], &[]).is_empty());
    }
}
