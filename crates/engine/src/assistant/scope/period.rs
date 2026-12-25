//! "Yesterday", "last week", "the last 3 days", "3 days ago". Weeks begin on
//! Monday.

use super::{Request, DAY_MS};

#[derive(Clone, Copy, PartialEq)]
enum Unit {
    Hour,
    Day,
    Week,
    Month,
}

/// From and until, in milliseconds.
pub fn period(request: &Request, now: i64) -> Option<(i64, i64)> {
    let today = crate::text::start_of_day(now);
    // As this Mac counts it: far ahead of UTC, the day there is another one.
    let weekday = crate::text::weekday(now);
    let monday = today - weekday * DAY_MS;
    let later = now + DAY_MS;
    if let Some(found) = counted(request, now, today, monday) {
        return Some(found);
    }
    if request.has(&["yesterday*", "நேற்று", "நேற்றைய", "बीते कल", "कल की", "कल के"])
    {
        Some((today - DAY_MS, today))
    } else if request.has(&["today*", "இன்று", "இன்றைய", "आज"]) {
        Some((today, later))
    } else if request.has(&[
        "last week*",
        "கடந்த வார",
        "போன வார",
        "पिछले हफ़्ते",
        "पिछले हफ्ते",
        "पिछले सप्ताह",
    ]) {
        Some((monday - 7 * DAY_MS, monday))
    } else if request.has(&["past week"]) {
        Some((today - 7 * DAY_MS, later))
    } else if request.has(&["this week*", "இந்த வார", "इस हफ़्ते", "इस हफ्ते", "इस सप्ताह"])
    {
        Some((monday, later))
    } else if request.has(&[
        "last month*",
        "past month",
        "கடந்த மாத",
        "போன மாத",
        "पिछले महीने",
    ]) {
        // Good enough: what a person means is seldom a calendar month.
        Some((today - 45 * DAY_MS, later))
    } else if request.has(&["this month*", "இந்த மாத", "इस महीने"]) {
        // "2026-12-24 Thu": the weekday follows the day.
        let date = crate::text::day(now);
        let days = date.get(8..10)?.parse::<i64>().ok()? - 1;
        // Midnight again, also when the clocks changed since the first.
        let first = crate::text::start_of_day(today - days * DAY_MS + DAY_MS / 2);
        Some((first, later))
    } else {
        since_weekday(request, today, weekday, later)
    }
}

/// "last Monday" is that day, "since Monday" everything from then on.
fn since_weekday(r: &Request, today: i64, weekday: i64, later: i64) -> Option<(i64, i64)> {
    const DAYS: [&str; 7] = [
        "monday",
        "tuesday",
        "wednesday",
        "thursday",
        "friday",
        "saturday",
        "sunday",
    ];
    (0..7).zip(DAYS).find_map(|(at, name)| {
        let back = match (weekday - at).rem_euclid(7) {
            0 => 7,
            n => n,
        };
        let start = today - back * DAY_MS;
        if r.has(&[&format!("since {name}")]) {
            Some((start, later))
        } else if r.has(&[&format!("last {name}")]) {
            Some((start, start + DAY_MS))
        } else {
            None
        }
    })
}

/// A number of days, weeks or months.
fn counted(r: &Request, now: i64, today: i64, monday: i64) -> Option<(i64, i64)> {
    const BEFORE: &[&str] = &["last", "past", "previous", "recent", "within"];
    let words: Vec<&str> = r.words().collect();
    for i in 0..words.len().saturating_sub(1) {
        let (Some(n), Some(unit)) = (number(words[i]), unit(words[i + 1])) else {
            continue;
        };
        let near = &words[i.saturating_sub(2)..i];
        let recent = near.iter().any(|w| {
            BEFORE.contains(w) || ["கடந்த", "பிந்தைய", "पिछल"].iter().any(|b| w.starts_with(b))
        });
        let after = words.get(i + 2).copied().unwrap_or_default();
        let ago = matches!(after, "ago" | "back" | "before" | "earlier")
            || after.starts_with("முன்")
            || after.starts_with("पहले");
        if recent {
            let from = match unit {
                Unit::Hour => now - n * DAY_MS / 24,
                Unit::Day => today - n * DAY_MS,
                Unit::Week => today - n * 7 * DAY_MS,
                Unit::Month => today - n * 31 * DAY_MS,
            };
            return Some((from, now + DAY_MS));
        }
        if ago {
            return Some(match unit {
                Unit::Hour => (now - (n + 1) * DAY_MS / 24, now - (n - 1) * DAY_MS / 24),
                Unit::Day => (today - n * DAY_MS, today - (n - 1) * DAY_MS),
                Unit::Week => (monday - n * 7 * DAY_MS, monday - (n - 1) * 7 * DAY_MS),
                Unit::Month => (
                    today - (n * 30 + 15) * DAY_MS,
                    today - (n * 30 - 15) * DAY_MS,
                ),
            });
        }
    }
    None
}

fn number(word: &str) -> Option<i64> {
    const WORDS: [&str; 10] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    let said = (1..).zip(WORDS).find(|(_, w)| *w == word).map(|(n, _)| n);
    let n = said.or(match word {
        "couple" => Some(2),
        "few" | "சில" | "कुछ" => Some(3),
        _ => word.parse().ok(),
    })?;
    (1..=400).contains(&n).then_some(n)
}

fn unit(word: &str) -> Option<Unit> {
    const UNITS: &[(&str, Unit)] = &[
        ("hour", Unit::Hour),
        ("day", Unit::Day),
        ("week", Unit::Week),
        ("month", Unit::Month),
        ("மணி", Unit::Hour),
        ("நாள்", Unit::Day),
        ("நாட்", Unit::Day),
        ("வார", Unit::Week),
        ("மாத", Unit::Month),
        ("घंट", Unit::Hour),
        ("दिन", Unit::Day),
        ("हफ़्त", Unit::Week),
        ("हफ्त", Unit::Week),
        ("सप्ताह", Unit::Week),
        ("महीन", Unit::Month),
    ];
    let found = UNITS.iter().find(|(start, _)| word.starts_with(start));
    found.map(|(_, unit)| *unit)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many days ago it begins and ends.
    fn days(text: &str) -> Option<(i64, i64)> {
        let now = crate::retention::now_ms();
        let today = crate::text::start_of_day(now);
        let ago = |ms: i64| (today - ms).div_euclid(DAY_MS);
        period(&Request::new(text), now).map(|(from, to)| (ago(from), ago(to)))
    }

    #[test]
    fn days_can_be_counted() {
        let from = |text: &str| days(text).map(|(from, _)| from);
        assert_eq!(from("last 3 days before what mention about rent"), Some(3));
        assert_eq!(from("What did we say in the past two weeks?"), Some(14));
        assert_eq!(from("notes from the last few days"), Some(3));
        assert_eq!(days("What was said 3 days ago?"), Some((3, 2)));
        assert_eq!(from("கடந்த 3 நாட்களில் என்ன பேசினோம்?"), Some(3));
        assert_eq!(from("पिछले 5 दिनों में क्या तय हुआ?"), Some(5));
        assert_eq!(days("The work takes 3 days, who does it?"), None);
        assert_eq!(days("What is due by Monday?"), None);
        assert!(days("What happened since Monday?").is_some());
    }

    #[test]
    fn this_month_begins_on_its_first_day() {
        let now = crate::retention::now_ms();
        let (from, to) = period(&Request::new("What did we decide this month?"), now)
            .expect("a month is a time");
        assert!(crate::text::day(from).contains("-01 "));
        assert_eq!(crate::text::day(from)[..7], crate::text::day(now)[..7]);
        assert!(from <= now && now < to);
    }

    /// Far ahead of UTC, midnight here is still the day before there. Run in a
    /// process of its own, because the time zone belongs to the whole process.
    #[test]
    fn a_week_begins_on_monday_far_ahead_of_utc() {
        const ZONE: &str = "Pacific/Kiritimati";
        if std::env::var("TZ").as_deref() != Ok(ZONE) {
            let name = concat!(module_path!(), "::a_week_begins_on_monday_far_ahead_of_utc");
            let name = name.split_once("::").map_or(name, |(_, rest)| rest);
            let again = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name])
                .env("TZ", ZONE)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&again.stdout);
            assert!(said.contains("1 passed"), "{said}");
            return;
        }
        let now = crate::retention::now_ms();
        let today = crate::text::start_of_day(now);
        let begins = |text: &str| period(&Request::new(text), now).unwrap().0;
        let monday = begins("What did we decide this week?");
        assert!(crate::text::day(monday).ends_with("Mon"));
        assert!((0..7).contains(&((today - monday) / DAY_MS)));
        assert_eq!(begins("What did we decide last week?"), monday - 7 * DAY_MS);
        assert!(crate::text::day(begins("What happened since Friday?")).ends_with("Fri"));
    }
}
