//! How a person left the window of the quick notes.

use crate::db::to_json;
use crate::error::{invalid, R};
use crate::notes::place::QUICK;
use crate::store::now_ms;
use crate::Store;
use md_types::{QuickDesk, Result};
use rusqlite::{Connection, OptionalExtension};

const MAX_TABS: usize = 12;
const LARGEST_TEXT: u8 = 2;
/// Points of one side of a window.
const MAX_SIDE: u32 = 20_000;

/// As it was saved. One that cannot be read is no reason to fail.
pub(super) fn load(db: &Connection) -> R<QuickDesk> {
    let desk: Option<String> = db
        .query_row("SELECT desk FROM quick_desk", [], |r| r.get(0))
        .optional()?;
    Ok(desk
        .and_then(|d| serde_json::from_str(&d).ok())
        .unwrap_or_default())
}

/// Without what is not there any more.
fn cleaned(db: &Connection, desk: QuickDesk) -> QuickDesk {
    let mut open: Vec<String> = vec![];
    for id in desk.open {
        if !open.contains(&id) && (QUICK.exists)(db, &id).is_ok() {
            open.push(id);
        }
    }
    QuickDesk {
        current: desk.current.filter(|id| open.contains(id)),
        open,
        text_size: desk.text_size.min(LARGEST_TEXT),
        large: desk
            .large
            .filter(|(w, h)| [w, h].iter().all(|side| (1..=MAX_SIDE).contains(*side))),
        ..desk
    }
}

impl Store {
    pub fn quick_desk(&self) -> Result<QuickDesk> {
        self.0.read(|db| Ok(cleaned(db, load(db)?)))
    }

    /// Also removes notes that are empty when their tab closes. Returns whether
    /// there were any.
    pub fn save_quick_desk(&self, desk: &QuickDesk) -> Result<bool> {
        if desk.open.len() > MAX_TABS {
            return Err(invalid("Up to 12 notes can be open. Close one first."));
        }
        self.0.write(|tx| {
            let before = load(tx)?.open;
            let desk = cleaned(tx, desk.clone());
            let mut removed = 0;
            for closed in before.iter().filter(|id| !desk.open.contains(id)) {
                removed += tx.execute(
                    "UPDATE quick_notes SET deleted_at_ms = ?2
                     WHERE id = ?1 AND doc IS NULL AND deleted_at_ms IS NULL",
                    (closed, now_ms()),
                )?;
            }
            tx.execute(
                "INSERT INTO quick_desk (id, desk) VALUES (1, ?1)
                 ON CONFLICT (id) DO UPDATE SET desk = excluded.desk",
                [to_json(&desk)?],
            )?;
            Ok(removed > 0)
        })
    }
}
