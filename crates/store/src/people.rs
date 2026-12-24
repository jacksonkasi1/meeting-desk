//! The people a person has told apart by name.

use crate::Store;
use md_types::Result;

/// Someone who spoke, by the name a person gave them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub meeting_count: u32,
}

impl Store {
    /// In alphabetical order. The same name in several meetings is taken for
    /// one person. Automatic names such as "Speaker 1" are left out, and so
    /// are meetings in the Trash.
    pub fn people(&self) -> Result<Vec<Person>> {
        self.0.read(|db| {
            let mut statement = db.prepare_cached(
                "SELECT s.name, count(DISTINCT s.meeting_id)
                 FROM speakers s
                 JOIN meetings m ON m.id = s.meeting_id AND m.trashed_at_ms IS NULL
                 WHERE s.renamed AND s.merged_into IS NULL
                 GROUP BY s.name ORDER BY s.name COLLATE NOCASE, s.name",
            )?;
            let rows = statement.query_map([], |r| {
                Ok(Person {
                    name: r.get(0)?,
                    meeting_count: r.get(1)?,
                })
            })?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }
}
