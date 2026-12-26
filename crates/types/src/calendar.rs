//! What the Calendar of this Mac says about a day. See docs/calendar.md.

use serde::Serialize;
use ts_rs::TS;

/// One event of the Mac's own Calendar. Read when the page asks for a day and
/// given to the page alone: it is never stored, indexed or logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CalendarEvent {
    /// Empty when the event has none.
    pub title: String,
    #[ts(type = "number")]
    pub starts_at_ms: i64,
    #[ts(type = "number")]
    pub ends_at_ms: i64,
    /// It has no time of day.
    pub all_day: bool,
}
