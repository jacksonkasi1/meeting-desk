//! Days and times as people on this Mac count them, in a form every model
//! reads.

fn local(ms: i64) -> libc::tm {
    let seconds: libc::time_t = ms.div_euclid(1000);
    // SAFETY: a zeroed `tm` is valid, and localtime_r only writes to it.
    unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut time);
        time
    }
}

/// Such as "2026-12-24T14:05:00+05:30".
pub(crate) fn moment(ms: i64) -> String {
    let t = local(ms);
    let ahead = t.tm_gmtoff / 60;
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{}{:02}:{:02}",
        t.tm_year + 1900,
        t.tm_mon + 1,
        t.tm_mday,
        t.tm_hour,
        t.tm_min,
        t.tm_sec,
        if ahead < 0 { '-' } else { '+' },
        ahead.abs() / 60,
        ahead.abs() % 60
    )
}

/// Such as "1:02:03", from the start of a meeting.
pub(crate) fn clock(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// The first millisecond of a day given as "2026-12-24", moved by some days.
/// None if there is no such day.
pub(crate) fn day_start(text: &str, later: i32) -> Option<i64> {
    let mut parts = text.split('-');
    let mut number = |digits: usize| -> Option<i32> {
        let part = parts.next()?;
        let fits = part.len() == digits && part.bytes().all(|b| b.is_ascii_digit());
        fits.then(|| part.parse().ok())?
    };
    let (year, month, day) = (number(4)?, number(2)?, number(2)?);
    if parts.next().is_some() || !(1970..=9998).contains(&year) {
        return None;
    }
    let start = |day: i32| {
        // SAFETY: a zeroed `tm` is valid, and mktime only reads and corrects it.
        unsafe {
            let mut time: libc::tm = std::mem::zeroed();
            (time.tm_year, time.tm_mon, time.tm_mday) = (year - 1900, month - 1, day);
            time.tm_isdst = -1;
            let seconds = libc::mktime(&mut time);
            (seconds, time.tm_mon, time.tm_mday)
        }
    };
    // It turns 30 February into a day of March.
    let (_, real_month, real_day) = start(day);
    ((real_month, real_day) == (month - 1, day)).then(|| start(day + later).0 * 1000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn days_are_those_of_this_mac() {
        let start = day_start("2026-12-24", 0).unwrap();
        assert!(moment(start).starts_with("2026-12-24T00:00:00"));
        let next = day_start("2026-12-31", 1).unwrap();
        assert!(moment(next).starts_with("2027-01-01T00:00:00"));
    }

    #[test]
    fn what_is_no_day_is_refused() {
        for text in [
            "2026-02-30",
            "2026-13-01",
            "24-12-2026",
            "2026-12",
            "2026-12-24-1",
            "",
            "+026-12-24",
        ] {
            assert_eq!(day_start(text, 0), None, "{text}");
        }
    }

    #[test]
    fn a_clock_goes_on_after_an_hour() {
        assert_eq!(clock(3_723_900), "1:02:03");
        assert_eq!(clock(5000), "0:00:05");
    }
}
