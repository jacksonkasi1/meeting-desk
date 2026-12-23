//! The host clock and the meeting timeline derived from it.

/// Monotonic microseconds from an arbitrary origin.
pub trait Clock: Send + Sync {
    fn now_us(&self) -> i64;
}

pub struct HostClock;

impl Clock for HostClock {
    /// Unlike `Instant`, this keeps counting while the Mac sleeps, so a sleep
    /// during a meeting appears on the timeline as the gap it was.
    #[cfg(target_os = "macos")]
    fn now_us(&self) -> i64 {
        let mut time = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        // SAFETY: `time` is a valid destination and the clock always exists.
        unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC_RAW, &mut time) };
        time.tv_sec * 1_000_000 + time.tv_nsec / 1_000
    }

    #[cfg(not(target_os = "macos"))]
    fn now_us(&self) -> i64 {
        use std::{sync::OnceLock, time::Instant};
        // Global because an `Instant` has no absolute value; only differences
        // from this origin are used.
        static ORIGIN: OnceLock<Instant> = OnceLock::new();
        ORIGIN.get_or_init(Instant::now).elapsed().as_micros() as i64
    }
}

/// One stretch of recording between start/resume and pause/stop.
#[derive(Debug, Clone, Copy)]
struct Epoch {
    host_start: i64,
    host_end: Option<i64>,
    meeting_start: i64,
}

/// The part of a chunk that belongs to the recording.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Piece {
    pub epoch: usize,
    /// Host time covered.
    pub host_start: i64,
    pub host_end: i64,
    /// The same span on the meeting timeline.
    pub start_us: i64,
    pub end_us: i64,
}

/// Maps host time to meeting time, which excludes pauses. Grows by one small
/// entry per pause.
#[derive(Debug, Default)]
pub struct Timeline {
    epochs: Vec<Epoch>,
}

impl Timeline {
    pub fn is_running(&self) -> bool {
        self.epochs.last().is_some_and(|e| e.host_end.is_none())
    }

    /// Starts or resumes. No effect while running.
    pub fn run(&mut self, now: i64) {
        if !self.is_running() {
            let meeting_start = self.elapsed_us(now);
            self.epochs.push(Epoch {
                host_start: now,
                host_end: None,
                meeting_start,
            });
        }
    }

    /// Pauses or stops. No effect while paused.
    pub fn halt(&mut self, now: i64) {
        if let Some(epoch) = self.epochs.last_mut() {
            epoch.host_end.get_or_insert(now.max(epoch.host_start));
        }
    }

    pub fn elapsed_us(&self, now: i64) -> i64 {
        self.epochs.last().map_or(0, |e| {
            e.meeting_start + (e.host_end.unwrap_or(now) - e.host_start).max(0)
        })
    }

    /// Cuts a host-time span into recorded pieces, oldest first.
    pub fn pieces(&self, start: i64, end: i64) -> Vec<Piece> {
        let mut out: Vec<Piece> = self
            .epochs
            .iter()
            .enumerate()
            .rev()
            .take_while(|(_, e)| e.host_end.is_none_or(|host_end| host_end > start))
            .filter_map(|(epoch, e)| {
                let host_start = start.max(e.host_start);
                let host_end = end.min(e.host_end.unwrap_or(i64::MAX));
                (host_end > host_start).then(|| Piece {
                    epoch,
                    host_start,
                    host_end,
                    start_us: e.meeting_start + host_start - e.host_start,
                    end_us: e.meeting_start + host_end - e.host_start,
                })
            })
            .collect();
        out.reverse();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_are_excluded() {
        let mut t = Timeline::default();
        assert_eq!(t.elapsed_us(50), 0);
        assert!(t.pieces(0, 100).is_empty());
        t.run(100);
        t.run(150);
        assert_eq!(t.elapsed_us(300), 200);
        t.halt(300);
        assert_eq!(t.elapsed_us(900), 200);
        t.run(1_000);
        assert_eq!(t.elapsed_us(1_100), 300);
        t.halt(1_100);
        t.halt(5_000);
        assert_eq!(t.elapsed_us(9_000), 300);
    }

    #[test]
    fn a_chunk_across_a_pause_is_cut_at_both_edges() {
        let mut t = Timeline::default();
        t.run(100);
        t.halt(300);
        t.run(400);
        let pieces = t.pieces(250, 450);
        assert_eq!(pieces.len(), 2);
        assert_eq!((pieces[0].host_start, pieces[0].host_end), (250, 300));
        assert_eq!((pieces[0].start_us, pieces[0].end_us), (150, 200));
        assert_eq!((pieces[1].host_start, pieces[1].host_end), (400, 450));
        assert_eq!((pieces[1].start_us, pieces[1].end_us), (200, 250));
        assert!(t.pieces(300, 400).is_empty());
        assert!(t.pieces(0, 100).is_empty());
    }

    #[test]
    fn the_host_clock_moves_forward() {
        let a = HostClock.now_us();
        std::thread::sleep(std::time::Duration::from_millis(5));
        assert!(HostClock.now_us() - a >= 4_000);
    }
}
