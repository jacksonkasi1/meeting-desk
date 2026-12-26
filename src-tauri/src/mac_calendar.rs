//! The events of a day from the Calendar of this Mac, through EventKit.
//!
//! Read-only and offline: EventKit answers from what macOS already holds,
//! which includes the accounts a person added to macOS. Nothing read here is
//! stored or logged. A title leaves this module only as the answer to the
//! page that asked. See docs/calendar.md.

use md_types::{AppError, CalendarEvent, ErrorCode, MicPermission, Result};

/// The most a day lists. A calendar with more on one day is not a list of
/// meetings to record.
const MOST_EVENTS: usize = 100;
/// The longest stretch that is read at once: a day, with room for the hour
/// that clocks gain when they change.
const LONGEST_MS: i64 = 26 * 60 * 60 * 1000;
/// As long as the title of a meeting may be.
const LONGEST_TITLE: usize = 300;

/// What macOS allows. Never asks.
pub fn permission() -> MicPermission {
    native::permission()
}

/// Shows the question of macOS if a person has not decided yet, and waits for
/// the answer. Call it from a worker thread.
pub fn request_permission() -> MicPermission {
    if permission() == MicPermission::NotDetermined {
        native::ask();
    }
    // The system's own status is the answer, not what the callback claimed.
    permission()
}

/// The events that touch the time from `from_ms` to `to_ms`, the earliest
/// first.
pub fn events(from_ms: i64, to_ms: i64) -> Result<Vec<CalendarEvent>> {
    check_span(from_ms, to_ms)?;
    if permission() != MicPermission::Granted {
        return Err(AppError::new(
            ErrorCode::PermissionDenied,
            "Meeting Desk may not read the Calendar of this Mac.",
        )
        .with_action("Allow it in System Settings, Privacy & Security, Calendars."));
    }
    Ok(listed(native::events(from_ms, to_ms)))
}

fn check_span(from_ms: i64, to_ms: i64) -> Result<()> {
    if from_ms < 0 || to_ms <= from_ms || to_ms - from_ms > LONGEST_MS {
        return Err(AppError::new(
            ErrorCode::InvalidInput,
            "The Calendar is read one day at a time.",
        ));
    }
    Ok(())
}

/// In the order of a day: those without a time first, then by their start. A
/// title is one line that a meeting can take as its own.
fn listed(mut events: Vec<CalendarEvent>) -> Vec<CalendarEvent> {
    for event in &mut events {
        event.title = one_line(&event.title);
    }
    events.sort_by(|a, b| {
        (!a.all_day, a.starts_at_ms, &a.title).cmp(&(!b.all_day, b.starts_at_ms, &b.title))
    });
    events.truncate(MOST_EVENTS);
    events
}

fn one_line(title: &str) -> String {
    let words: Vec<&str> = title
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    words.join(" ").chars().take(LONGEST_TITLE).collect()
}

mod native {
    use block2::RcBlock;
    use md_types::{CalendarEvent, MicPermission};
    use objc2::rc::{autoreleasepool, Retained};
    use objc2::runtime::{AnyObject, Bool};
    use objc2::{class, msg_send};
    use objc2_foundation::{NSError, NSString};
    use std::{sync::mpsc, time::Duration};

    // Tauri links AppKit and WebKit, but nothing else needs EventKit.
    #[link(name = "EventKit", kind = "framework")]
    extern "C" {}

    /// `EKEntityTypeEvent`.
    const EVENT: usize = 0;
    /// `EKAuthorizationStatus`. Everything but these two is a refusal:
    /// restricted, denied, and write-only, with which nothing can be read.
    const NOT_DETERMINED: isize = 0;
    const FULL_ACCESS: isize = 3;
    /// Long enough for a person to be away from the desk; bounded so a lost
    /// callback cannot hold the thread for good.
    const LONGEST_WAIT: Duration = Duration::from_secs(10 * 60);

    pub fn permission() -> MicPermission {
        // SAFETY: a class method that takes the kind of entry and returns an
        // integer, as declared by EventKit.
        let status: isize =
            unsafe { msg_send![class!(EKEventStore), authorizationStatusForEntityType: EVENT] };
        match status {
            FULL_ACCESS => MicPermission::Granted,
            NOT_DETERMINED => MicPermission::NotDetermined,
            _ => MicPermission::Denied,
        }
    }

    /// A store is made for each request and dropped after it: one that was
    /// made before a person allowed the Calendar would go on seeing nothing.
    fn store() -> Retained<AnyObject> {
        // SAFETY: `new` returns an owned, initialised store.
        unsafe { msg_send![class!(EKEventStore), new] }
    }

    /// The app's Info.plist must contain `NSCalendarsFullAccessUsageDescription`,
    /// or macOS refuses without asking.
    pub fn ask() {
        let (tx, rx) = mpsc::channel();
        let answered = RcBlock::new(move |_granted: Bool, _error: *mut NSError| {
            let _ = tx.send(());
        });
        let store = store();
        // SAFETY: the block has the signature the method declares and owns
        // all it touches; EventKit copies it before returning. The store
        // lives until the answer is in.
        let _: () =
            unsafe { msg_send![&*store, requestFullAccessToEventsWithCompletion: &*answered] };
        let _ = rx.recv_timeout(LONGEST_WAIT);
    }

    /// Whether this macOS knows the question `ask` puts.
    #[cfg(test)]
    pub fn can_ask() -> bool {
        // SAFETY: a class method of NSObject that takes a selector.
        unsafe {
            msg_send![
                class!(EKEventStore),
                instancesRespondToSelector: objc2::sel!(requestFullAccessToEventsWithCompletion:)
            ]
        }
    }

    pub fn events(from_ms: i64, to_ms: i64) -> Vec<CalendarEvent> {
        // A worker thread has no pool of its own for what EventKit hands out.
        autoreleasepool(|_| {
            let store = store();
            let (from, to) = (date(from_ms), date(to_ms));
            let every_calendar: Option<&AnyObject> = None;
            // SAFETY: two dates and no list of calendars, which means all of
            // them; the answers are an NSPredicate and an NSArray of EKEvent,
            // read only with the methods those classes declare.
            unsafe {
                let wanted: Retained<AnyObject> = msg_send![
                    &*store,
                    predicateForEventsWithStartDate: &*from,
                    endDate: &*to,
                    calendars: every_calendar,
                ];
                let found: Option<Retained<AnyObject>> =
                    msg_send![&*store, eventsMatchingPredicate: &*wanted];
                let Some(found) = found else {
                    return Vec::new();
                };
                let count: usize = msg_send![&*found, count];
                (0..count)
                    .filter_map(|index| {
                        let event: Retained<AnyObject> = msg_send![&*found, objectAtIndex: index];
                        read(&event)
                    })
                    .collect()
            }
        })
    }

    /// # Safety
    /// `event` is an `EKEvent`.
    unsafe fn read(event: &AnyObject) -> Option<CalendarEvent> {
        let title: Option<Retained<NSString>> = msg_send![event, title];
        let start: Option<Retained<AnyObject>> = msg_send![event, startDate];
        let end: Option<Retained<AnyObject>> = msg_send![event, endDate];
        let all_day: bool = msg_send![event, isAllDay];
        let starts_at_ms = millis(&*start?);
        Some(CalendarEvent {
            title: title.map(|t| t.to_string()).unwrap_or_default(),
            starts_at_ms,
            ends_at_ms: end.map_or(starts_at_ms, |end| millis(&end)),
            all_day,
        })
    }

    fn date(ms: i64) -> Retained<AnyObject> {
        let seconds = ms as f64 / 1_000.0;
        // SAFETY: a class method that takes seconds and returns a date.
        unsafe { msg_send![class!(NSDate), dateWithTimeIntervalSince1970: seconds] }
    }

    fn millis(date: &AnyObject) -> i64 {
        // SAFETY: `date` is an NSDate, whose method returns seconds.
        let seconds: f64 = unsafe { msg_send![date, timeIntervalSince1970] };
        (seconds * 1_000.0).round() as i64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(title: &str, starts_at_ms: i64, all_day: bool) -> CalendarEvent {
        CalendarEvent {
            title: title.into(),
            starts_at_ms,
            ends_at_ms: starts_at_ms + 1_800_000,
            all_day,
        }
    }

    #[test]
    fn a_day_is_listed_in_its_order_with_titles_of_one_line() {
        let found = vec![
            event("Stand-up", 9_000, false),
            event("  Budget\n review\t 2027 ", 3_000, false),
            event("Offsite", 5_000, true),
            event("", 1_000, false),
        ];
        let titles: Vec<String> = listed(found).into_iter().map(|e| e.title).collect();
        assert_eq!(titles, ["Offsite", "", "Budget review 2027", "Stand-up"]);
    }

    #[test]
    fn a_day_and_a_title_have_an_end() {
        let many = (0..500)
            .map(|i| event(&"x".repeat(900), i, false))
            .collect();
        let kept = listed(many);
        assert_eq!(kept.len(), MOST_EVENTS);
        assert!(kept
            .iter()
            .all(|e| e.title.chars().count() == LONGEST_TITLE));
    }

    #[test]
    fn only_a_day_at_a_time_is_read() {
        let day = 24 * 60 * 60 * 1000;
        assert!(check_span(1_000, 1_000 + day).is_ok());
        for (from, to) in [(5, 5), (9, 3), (-1, day), (0, 3 * day)] {
            let refused = check_span(from, to).unwrap_err();
            assert_eq!(refused.code, ErrorCode::InvalidInput);
        }
    }

    /// Reads the status only, which never asks and needs no permission.
    #[test]
    fn the_permission_can_be_read_without_asking() {
        let _ = permission();
    }

    /// Every message to EventKit is checked against what the class declares,
    /// on a day long ago that holds nothing. Where the tests may not read the
    /// Calendar, which is the usual case, nothing is read and nobody is asked.
    #[test]
    fn eventkit_is_asked_as_it_declares() {
        let day = 24 * 60 * 60 * 1000;
        let found = native::events(400 * day, 401 * day);
        if permission() != MicPermission::Granted {
            assert_eq!(found, []);
            assert_eq!(
                events(400 * day, 401 * day).unwrap_err().code,
                ErrorCode::PermissionDenied
            );
        }
        assert!(native::can_ask());
    }
}
