//! Finds the passages of transcripts that a question is about.

use crate::db::to_json;
use crate::search::fold;
use crate::Store;
use md_types::Result;

/// More words than this say nothing more about a question.
const MAX_WORDS: usize = 64;
/// A word inside another one, such as "is" in "this", counts for less.
const INSIDE: f32 = 0.25;

#[derive(Debug, Clone, PartialEq)]
pub struct FoundPassage {
    pub meeting_id: String,
    pub segment_id: String,
    /// Higher is better. Comparable only within one search.
    pub score: f32,
}

/// 1 when a word of `text` begins with `word`, less when it is only inside
/// one, 0 when it is not there. Beginnings, because words have endings.
fn presence(text: &str, word: &str) -> f32 {
    let mut found = 0.0;
    for (at, _) in text.match_indices(word) {
        let before = text[..at].chars().next_back();
        if !before.is_some_and(char::is_alphanumeric) {
            return 1.0;
        }
        found = INSIDE;
    }
    found
}

impl Store {
    /// Hands over the words of every passage of these meetings.
    pub fn each_passage(&self, meeting_ids: &[String], tell: &mut dyn FnMut(&str)) -> Result<()> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT g.text FROM transcript_segments g
                 JOIN meetings m ON m.id = g.meeting_id AND m.trashed_at_ms IS NULL
                 WHERE g.meeting_id IN (SELECT value FROM json_each(?1))",
            )?;
            let mut rows = statement.query([to_json(&meeting_ids)?])?;
            while let Some(row) = rows.next()? {
                tell(row.get_ref(0)?.as_str().map_err(rusqlite::Error::from)?);
            }
            Ok(())
        })
    }

    /// The passages in which most of `words` are said, best first. A word that
    /// few passages hold counts for more.
    pub fn find_passages(
        &self,
        meeting_ids: &[String],
        words: &[String],
        limit: usize,
    ) -> Result<Vec<FoundPassage>> {
        let mut folded: Vec<String> = vec![];
        for word in words.iter().map(|w| fold(w.trim())) {
            if !word.is_empty() && !folded.contains(&word) && folded.len() < MAX_WORDS {
                folded.push(word);
            }
        }
        if folded.is_empty() || limit == 0 {
            return Ok(vec![]);
        }
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT g.meeting_id, g.id, g.text_search FROM transcript_segments g
                 JOIN meetings m ON m.id = g.meeting_id AND m.trashed_at_ms IS NULL
                 WHERE g.meeting_id IN (SELECT value FROM json_each(?1))
                 ORDER BY m.created_at_ms DESC, m.rowid DESC, g.start_ms, g.position",
            )?;
            let mut rows = statement.query([to_json(&meeting_ids)?])?;
            let mut all = 0u32;
            let mut holding = vec![0u32; folded.len()];
            let mut hits: Vec<(FoundPassage, Vec<f32>)> = vec![];
            while let Some(row) = rows.next()? {
                all += 1;
                let text = row.get_ref(2)?.as_str().map_err(rusqlite::Error::from)?;
                let present: Vec<f32> = folded.iter().map(|w| presence(text, w)).collect();
                if present.iter().all(|p| *p == 0.0) {
                    continue;
                }
                for (count, _) in holding.iter_mut().zip(&present).filter(|(_, p)| **p > 0.0) {
                    *count += 1;
                }
                let passage = FoundPassage {
                    meeting_id: row.get(0)?,
                    segment_id: row.get(1)?,
                    score: 0.0,
                };
                hits.push((passage, present));
            }
            let weights: Vec<f32> = holding
                .iter()
                .map(|n| (1.0 + all as f32 / (*n).max(1) as f32).ln())
                .collect();
            let mut found: Vec<FoundPassage> = hits
                .into_iter()
                .map(|(passage, present)| FoundPassage {
                    score: present.iter().zip(&weights).map(|(p, w)| p * w).sum(),
                    ..passage
                })
                .collect();
            // Stable, so equal ones stay newest first and in spoken order.
            found.sort_by(|a, b| b.score.total_cmp(&a.score));
            found.truncate(limit);
            Ok(found)
        })
    }
}
