//! How long each step of a dictation took, so that a delay can be found.
//! Times only: never what was said, or where. In memory, for the last few.

use md_types::{DictationTimes, VoiceService};
use std::collections::VecDeque;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const KEPT: usize = 10;

/// The present dictation.
pub struct Timing {
    began: Instant,
    service: Option<VoiceService>,
    ready: Option<Instant>,
    first: Option<Instant>,
    stopped: Option<Instant>,
    heard: Option<Instant>,
    written: Option<Instant>,
}

impl Timing {
    pub fn new(service: Option<VoiceService>, now: Instant) -> Self {
        Self {
            began: now,
            service,
            ready: None,
            first: None,
            stopped: None,
            heard: None,
            written: None,
        }
    }

    pub fn ready(&mut self, now: Instant) {
        self.ready.get_or_insert(now);
    }

    pub fn words(&mut self, now: Instant) {
        self.first.get_or_insert(now);
    }

    pub fn stopped(&mut self, now: Instant) {
        self.stopped.get_or_insert(now);
    }

    /// The last word is there.
    pub fn heard(&mut self, now: Instant) {
        self.heard.get_or_insert(now);
    }

    pub fn written(&mut self, now: Instant) {
        self.written.get_or_insert(now);
    }

    /// None if it did not go through all steps, as after a failure.
    pub fn inserted(&self, now: Instant) -> Option<DictationTimes> {
        let ms = |from: Instant, to: Instant| {
            u32::try_from(to.saturating_duration_since(from).as_millis()).unwrap_or(u32::MAX)
        };
        let (stopped, heard, written) = (self.stopped?, self.heard?, self.written?);
        let at = SystemTime::now().duration_since(UNIX_EPOCH).ok()?;
        Some(DictationTimes {
            at_ms: i64::try_from(at.as_millis()).ok()?,
            service: self.service,
            ready_ms: self.ready.map(|at| ms(self.began, at)),
            first_words_ms: self.first.map(|at| ms(self.began, at)),
            last_words_ms: ms(stopped, heard),
            writing_ms: ms(heard, written),
            inserting_ms: ms(written, now),
            correction: None,
        })
    }
}

/// The newest first.
pub fn keep(all: &mut VecDeque<DictationTimes>, times: DictationTimes) {
    all.push_front(times);
    all.truncate(KEPT);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn each_step_is_measured_on_its_own() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut timing = Timing::new(Some(VoiceService::Codex), began);
        timing.ready(at(1300));
        timing.words(at(2400));
        timing.words(at(2500));
        timing.stopped(at(5000));
        assert!(timing.inserted(at(5100)).is_none(), "not finished");
        timing.heard(at(6200));
        timing.written(at(6500));
        let times = timing.inserted(at(6550)).unwrap();
        assert_eq!(
            (times.ready_ms, times.first_words_ms),
            (Some(1300), Some(2400))
        );
        assert_eq!(
            (times.last_words_ms, times.writing_ms, times.inserting_ms),
            (1200, 300, 50)
        );
        let mut all = VecDeque::new();
        (0..20).for_each(|_| keep(&mut all, times.clone()));
        assert_eq!(all.len(), KEPT);
    }
}
