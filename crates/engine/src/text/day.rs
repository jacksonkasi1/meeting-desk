//! Days as people on this Mac count them.

/// Such as "2026-12-24 Thu", so that "last week" and "on Monday" have a
/// meaning.
pub(crate) fn day(ms: i64) -> String {
    let time = local(ms);
    const DAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    let weekday = DAYS.get(time.tm_wday as usize).unwrap_or(&"");
    format!(
        "{:04}-{:02}-{:02} {weekday}",
        time.tm_year + 1900,
        time.tm_mon + 1,
        time.tm_mday
    )
}

/// Days since Monday.
pub(crate) fn weekday(ms: i64) -> i64 {
    (i64::from(local(ms).tm_wday) + 6).rem_euclid(7)
}

/// Midnight before this moment.
pub(crate) fn start_of_day(ms: i64) -> i64 {
    let time = local(ms);
    let since =
        (i64::from(time.tm_hour) * 60 + i64::from(time.tm_min)) * 60 + i64::from(time.tm_sec);
    (ms.div_euclid(1000) - since) * 1000
}

fn local(ms: i64) -> libc::tm {
    let seconds: libc::time_t = ms.div_euclid(1000);
    // SAFETY: a zeroed `tm` is valid, and localtime_r only writes to it.
    unsafe {
        let mut time: libc::tm = std::mem::zeroed();
        libc::localtime_r(&seconds, &mut time);
        time
    }
}
