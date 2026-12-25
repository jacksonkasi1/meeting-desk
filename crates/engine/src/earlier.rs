//! Who of the people a transcript already has is speaking in a part that was
//! recorded later. The voices of the whole meeting are told apart together,
//! and each is then compared with who the transcript says spoke at the same
//! time on the earlier tracks. That follows every correction a person made.

use crate::align::Turn;
use md_types::Segment;
use std::collections::HashMap;

/// Less than this heard of a voice in the earlier parts settles nothing.
const LEAST_MS: i64 = 2000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Voice {
    /// A speaker the transcript has, by id.
    Known(String),
    /// Heard before, but as more than one person or hardly at all. Added as
    /// someone new and marked for review, never given to one of them.
    Unclear,
}

/// The voices that were heard in the earlier parts, by their number in
/// `turns`. One that is not in the result was not heard there: someone new.
/// `turns` are by track number, `earlier` the numbers of the tracks the
/// transcript was written from.
pub fn known_voices(
    earlier: &[u32],
    turns: &[Vec<Turn>],
    segments: &[Segment],
) -> HashMap<usize, Voice> {
    // Per voice: time shared with each speaker, None for passages of nobody.
    let mut shared: HashMap<usize, HashMap<Option<&str>, i64>> = HashMap::new();
    for &track in earlier {
        let Some(turns) = turns.get(track as usize) else {
            continue;
        };
        let said: Vec<&Segment> = segments.iter().filter(|s| s.track_index == track).collect();
        for turn in turns {
            let Some(voice) = turn.speaker else { continue };
            for s in &said {
                let both = s.end_ms.min(turn.end_ms) - s.start_ms.max(turn.start_ms);
                if both > 0 {
                    let with = shared.entry(voice).or_default();
                    *with.entry(s.speaker_id.as_deref()).or_default() += both;
                }
            }
        }
    }
    shared
        .into_iter()
        .map(|(voice, with)| {
            let all: i64 = with.values().sum();
            let most = with
                .iter()
                .filter_map(|(speaker, ms)| Some(((*speaker)?, *ms)))
                // The same answer every time two are heard equally long.
                .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(a.0)));
            let voice_is = match most {
                Some((speaker, ms)) if ms >= LEAST_MS && ms * 3 >= all * 2 => {
                    Voice::Known(speaker.to_owned())
                }
                _ => Voice::Unclear,
            };
            (voice, voice_is)
        })
        .collect()
}

/// The name for the next speaker nobody has named: the first number that is
/// free, after those there are.
pub fn next_name(taken: &[String]) -> String {
    (taken.len() + 1..)
        .map(|n| format!("Speaker {n}"))
        .find(|name| !taken.contains(name))
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(track: u32, start_ms: i64, end_ms: i64, speaker: Option<&str>) -> Segment {
        Segment {
            id: format!("{track}-{start_ms}"),
            track_index: track,
            start_ms,
            end_ms,
            speaker_id: speaker.map(str::to_owned),
            original_speaker_id: None,
            text: String::new(),
            edited: false,
            language: None,
            review: vec![],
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
    fn a_voice_is_whoever_the_transcript_says_spoke_then() {
        let segments = [
            said(0, 0, 10_000, Some("ana")),
            said(0, 10_000, 20_000, Some("ben")),
            // A person gave this passage to Ana, though the voice is Ben's.
            said(0, 20_000, 23_000, Some("ana")),
        ];
        let turns = vec![
            vec![turn(0, 10_000, 4), turn(10_000, 23_000, 7)],
            // The new part: both are heard again, and someone else.
            vec![turn(60_000, 70_000, 4), turn(70_000, 80_000, 9)],
        ];
        let known = known_voices(&[0], &turns, &segments);
        assert_eq!(known.get(&4), Some(&Voice::Known("ana".into())));
        assert_eq!(known.get(&7), Some(&Voice::Known("ben".into())));
        assert_eq!(known.get(&9), None, "not heard before: someone new");
    }

    #[test]
    fn a_voice_that_was_two_people_or_hardly_heard_is_nobody_known() {
        let segments = [
            said(0, 0, 10_000, Some("ana")),
            said(0, 10_000, 20_000, Some("ben")),
            said(0, 30_000, 31_000, Some("cy")),
            said(0, 40_000, 50_000, None),
        ];
        let turns = vec![vec![
            turn(0, 20_000, 1),
            turn(30_000, 31_000, 2),
            turn(40_000, 50_000, 3),
        ]];
        let known = known_voices(&[0], &turns, &segments);
        for voice in [1, 2, 3] {
            assert_eq!(known.get(&voice), Some(&Voice::Unclear), "voice {voice}");
        }
        // What is said on another track says nothing about this one.
        assert!(known_voices(&[1], &turns, &segments).is_empty());
    }

    #[test]
    fn new_speakers_are_numbered_after_those_there_are() {
        let taken = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        assert_eq!(next_name(&taken(&["Speaker 1", "Ana"])), "Speaker 3");
        assert_eq!(next_name(&taken(&["Speaker 3", "Ana"])), "Speaker 4");
        assert_eq!(next_name(&[]), "Speaker 1");
    }
}
