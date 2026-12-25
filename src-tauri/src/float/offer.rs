//! The question whether a corrected word belongs in the dictionary. Nobody has
//! to answer it: the word is saved when its time is over, and can be undone.

use md_types::{DictionaryWord, LearnOffer};
use std::time::{Duration, Instant};

const SHOWN: Duration = Duration::from_secs(3);

pub struct Offer {
    pub word: DictionaryWord,
    added: bool,
    /// What is left of the time, which stands still under the pointer.
    left: Duration,
    since: Instant,
}

impl Offer {
    pub fn new(word: DictionaryWord, now: Instant) -> Self {
        Self {
            word,
            added: false,
            left: SHOWN,
            since: now,
        }
    }

    pub fn shown(&self) -> LearnOffer {
        LearnOffer {
            word: self.word.write.clone(),
            added: self.added,
        }
    }

    pub fn is_added(&self) -> bool {
        self.added
    }

    /// Says so for as long again, with a way back.
    pub fn add(&mut self, now: Instant) {
        self.added = true;
        self.left = SHOWN;
        self.since = now;
    }

    /// Whether its time is over.
    pub fn is_over(&mut self, inside: bool, now: Instant) -> bool {
        if !inside {
            self.left = self.left.saturating_sub(now - self.since);
        }
        self.since = now;
        self.left.is_zero()
    }

    pub fn until(&self) -> Instant {
        self.since + self.left
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_goes_after_three_seconds_away_from_the_pointer() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut offer = Offer::new(DictionaryWord::default(), began);
        assert!(!offer.is_over(false, at(2000)));
        assert!(!offer.is_over(true, at(9000)), "it stands still");
        assert_eq!(offer.until(), at(10_000));
        assert!(!offer.is_over(false, at(9900)));
        assert!(offer.is_over(false, at(10_000)));

        let mut offer = Offer::new(DictionaryWord::default(), began);
        offer.is_over(false, at(2900));
        offer.add(at(2950));
        assert!(offer.shown().added && !offer.is_over(false, at(5900)));
        assert!(offer.is_over(false, at(6000)));
    }
}
