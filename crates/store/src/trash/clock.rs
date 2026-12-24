//! Time as the Trash counts it. The clock of a Mac can be wrong and be set
//! while the app runs or is closed, and a meeting must not go early for that.
//!
//! - Since the same start of the Mac, its own counter says how much time has
//!   passed. It also counts sleep, and setting the clock does not move it.
//! - Across a restart only the clock on the wall can tell. A gap it claims is
//!   believed up to a week, so a wrong year cannot empty the Trash. The time
//!   since the start is certain and always counts.

use crate::error::R;
use rusqlite::{Connection, OptionalExtension};
use std::time::{SystemTime, UNIX_EPOCH};

const WEEK_MS: i64 = 7 * 86_400_000;

/// What the Mac says about the time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moment {
    /// Differs after every start of the Mac. Empty when it is not known.
    pub boot: String,
    /// Since that start, sleep included.
    pub up_ms: i64,
    /// By the clock, which can be wrong.
    pub wall_ms: i64,
}

impl Moment {
    pub fn now() -> Self {
        Self {
            boot: boot(),
            up_ms: up_ms(),
            wall_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
        }
    }
}

fn boot() -> String {
    let mut text = [0u8; 64];
    let mut length = text.len();
    // SAFETY: the name ends with a zero and `length` is the size of `text`.
    let status = unsafe {
        libc::sysctlbyname(
            c"kern.bootsessionuuid".as_ptr(),
            text.as_mut_ptr().cast(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    if status != 0 {
        return String::new();
    }
    let known = text[..length.min(text.len())].split(|b| *b == 0).next();
    String::from_utf8_lossy(known.unwrap_or_default()).into_owned()
}

fn up_ms() -> i64 {
    let mut time = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    // SAFETY: `time` is valid for the call to write to.
    if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &mut time) } != 0 {
        return 0;
    }
    time.tv_sec * 1000 + time.tv_nsec / 1_000_000
}

/// The time that has passed between two moments, as far as it can be trusted.
fn passed(last: &Moment, now: &Moment) -> i64 {
    if now.boot == last.boot && !now.boot.is_empty() {
        return (now.up_ms - last.up_ms).max(0);
    }
    let certain = if now.boot.is_empty() { 0 } else { now.up_ms };
    let claimed = now.wall_ms.saturating_sub(last.wall_ms);
    claimed.clamp(certain, certain.max(WEEK_MS))
}

/// What the count is now. Saves nothing.
pub(super) fn read(db: &Connection, now: &Moment) -> R<i64> {
    let sql = "SELECT counted_ms, boot, up_ms, wall_ms FROM trash_clock WHERE id = 1";
    let last = db
        .query_row(sql, [], |r| {
            let last = Moment {
                boot: r.get(1)?,
                up_ms: r.get(2)?,
                wall_ms: r.get(3)?,
            };
            Ok((r.get::<_, i64>(0)?, last))
        })
        .optional()?;
    Ok(last.map_or(0, |(counted, last)| counted + passed(&last, now)))
}

/// Moves the count on to this moment and returns it.
pub(super) fn advance(db: &Connection, now: &Moment) -> R<i64> {
    let counted = read(db, now)?;
    db.execute(
        "INSERT OR REPLACE INTO trash_clock (id, counted_ms, boot, up_ms, wall_ms)
         VALUES (1, ?1, ?2, ?3, ?4)",
        (counted, &now.boot, now.up_ms, now.wall_ms),
    )?;
    Ok(counted)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400_000;
    const TODAY: i64 = 20_000 * DAY;

    fn at(boot: &str, up: i64, wall: i64) -> Moment {
        Moment {
            boot: boot.into(),
            up_ms: up,
            wall_ms: wall,
        }
    }

    #[test]
    fn setting_the_clock_changes_nothing_while_the_mac_is_on() {
        let start = at("a", DAY, TODAY);
        for wall in [0, TODAY - 400 * DAY, TODAY + 2 * DAY, TODAY + 4000 * DAY] {
            assert_eq!(passed(&start, &at("a", 3 * DAY, wall)), 2 * DAY);
        }
    }

    #[test]
    fn after_a_restart_the_clock_is_believed_for_a_week() {
        let last = at("a", 5 * DAY, TODAY);
        assert_eq!(passed(&last, &at("b", 0, TODAY + 3 * DAY)), 3 * DAY);
        assert_eq!(passed(&last, &at("b", 0, TODAY + 4000 * DAY)), 7 * DAY);
        // Set back: only the time since the start is sure.
        assert_eq!(passed(&last, &at("b", DAY, 0)), DAY);
        assert_eq!(passed(&last, &at("b", 0, 0)), 0);
        // On for longer than a week, which is certain.
        assert_eq!(passed(&last, &at("b", 9 * DAY, TODAY + 12 * DAY)), 9 * DAY);
    }

    #[test]
    fn an_unknown_start_is_never_taken_for_the_same() {
        let last = at("", 5 * DAY, TODAY);
        assert_eq!(passed(&last, &at("", 9 * DAY, TODAY)), 0);
        assert_eq!(passed(&last, &at("", 9 * DAY, TODAY + DAY)), DAY);
    }

    #[test]
    fn this_mac_tells_when_it_started() {
        let now = Moment::now();
        assert!(!now.boot.is_empty() && now.up_ms > 0 && now.wall_ms > 0);
        let next = Moment::now();
        assert!(next.boot == now.boot && next.up_ms >= now.up_ms);
    }
}
