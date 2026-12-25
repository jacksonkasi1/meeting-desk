//! Brings together what was found by words and what was found by meaning. The
//! two kinds of scores cannot be compared, so only the ranks count (reciprocal
//! rank fusion).

use super::chat::stands_alone;
use super::material::Known;
use super::{Mind, Near, Question};
use md_store::{FoundPassage, NearPiece};
use md_types::{MeetingPart, Result};
use std::collections::HashMap;

/// Softens the lead of the first ranks. The usual value.
const SOFTENING: f32 = 60.0;
/// Pieces that are looked at.
const MOST_NEAR: usize = 24;
/// Closeness of texts that have nothing to do with each other. Below this
/// nothing is found, even if nothing is closer.
const LEAST: f32 = 0.2;
/// Closeness of what may be shown to a person without a model reading it.
const CLEAR: f32 = 0.35;

pub fn share(rank: usize) -> f32 {
    1.0 / (SOFTENING + rank as f32)
}

/// What the person asks about, with the question before when this one cannot
/// stand alone.
pub fn asked_about(q: &Question) -> String {
    match q.last().filter(|_| !stands_alone(q)) {
        Some(turn) => q.as_said(&format!("{}\n{}", turn.request, q.request.text)),
        None => q.as_said(&q.request.text),
    }
}

pub fn near(mind: &mut Mind, question: &str, meetings: &[String]) -> Vec<NearPiece> {
    let wish = Near {
        question,
        meetings,
        part: None,
        limit: MOST_NEAR,
    };
    let mut found = (mind.near)(&wish);
    found.retain(|p| p.score >= LEAST);
    found
}

/// Only what clearly is about it, of one part.
pub fn clearly_near(
    mind: &mut Mind,
    question: &str,
    meetings: &[String],
    part: MeetingPart,
    limit: usize,
) -> Vec<NearPiece> {
    let mut found = (mind.near)(&Near {
        question,
        meetings,
        part: Some(part),
        limit,
    });
    found.retain(|p| p.score >= CLEAR);
    found
}

/// Everything found for a question.
#[derive(Default)]
pub struct Found {
    /// By words, best first.
    pub words: Vec<FoundPassage>,
    /// By meaning, best first.
    pub near: Vec<NearPiece>,
    /// Meetings and names of people the question gives.
    pub people: Vec<(String, String)>,
}

impl Found {
    pub fn people(
        mind: &Mind,
        about: &Known,
        meetings: &[String],
    ) -> Result<Vec<(String, String)>> {
        let mut people = mind.store.speakers_in(meetings)?;
        people.retain(|(_, name)| about.gives(name));
        Ok(people)
    }

    /// How much each meeting has to do with the question. Those that are
    /// missing have nothing.
    pub fn meetings(&self) -> HashMap<&str, f32> {
        let mut shares: HashMap<&str, f32> = HashMap::new();
        let by_words = self.words.iter().map(|f| f.meeting_id.as_str());
        let by_meaning = self.near.iter().map(|f| f.meeting_id.as_str());
        for (id, rank) in ranked(by_words).chain(ranked(by_meaning)) {
            *shares.entry(id).or_default() += share(rank);
        }
        for (id, share) in &mut shares {
            if self.people.iter().any(|(meeting, _)| meeting == id) {
                *share += self::share(1);
            }
        }
        shares
    }

    /// The rank by meaning of a piece with these passages.
    pub fn rank_near(
        &self,
        meeting_id: &str,
        part: MeetingPart,
        passages: &[String],
    ) -> Option<usize> {
        let holds = |p: &NearPiece| {
            let same = p.passages.iter().any(|id| passages.contains(id));
            // A summary is meant as a whole.
            same || part == MeetingPart::Summary && p.passages.is_empty()
        };
        let mut near = self.near.iter();
        let at = near.position(|p| p.part == part && p.meeting_id == meeting_id && holds(p));
        at.map(|at| at + 1)
    }

    pub fn is_named(&self, meeting_id: &str, speaker: Option<&str>) -> bool {
        let mut people = self.people.iter();
        speaker.is_some_and(|s| people.any(|(m, name)| m == meeting_id && name == s))
    }
}

/// Each one at the place where it comes first, counted from 1.
fn ranked<'a>(ids: impl Iterator<Item = &'a str>) -> impl Iterator<Item = (&'a str, usize)> {
    let mut seen: Vec<&str> = vec![];
    for id in ids {
        if !seen.contains(&id) {
            seen.push(id);
        }
    }
    seen.into_iter().enumerate().map(|(at, id)| (id, at + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_both_ways_find_comes_first() {
        let word = |id: &str| FoundPassage {
            meeting_id: id.into(),
            segment_id: format!("{id}1"),
            score: 9.0,
        };
        let close = |id: &str| NearPiece {
            meeting_id: id.into(),
            part: MeetingPart::Transcript,
            passages: vec![format!("{id}1"), format!("{id}2")],
            score: 0.4,
        };
        let mut found = Found {
            words: vec![word("a"), word("a"), word("b")],
            near: vec![close("c"), close("b")],
            people: vec![],
        };
        let order = |found: &Found| {
            let mut all: Vec<_> = found.meetings().into_iter().collect();
            all.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
            let ids = all.iter().map(|(id, _)| *id);
            ids.collect::<String>()
        };
        assert_eq!(order(&found), "bac");
        let rank = |id: &str| found.rank_near("b", MeetingPart::Transcript, &[id.into()]);
        assert_eq!((rank("b2"), rank("c1")), (Some(2), None));
        found.people = vec![("c".into(), "Asha".into())];
        assert_eq!(order(&found), "cba");
        assert!(found.is_named("c", Some("Asha")) && !found.is_named("a", Some("Asha")));
    }
}
