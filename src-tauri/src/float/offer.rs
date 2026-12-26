//! The question whether a corrected word belongs in the dictionary. Nobody has
//! to answer it: a misheard name is saved when its time is over, and can be
//! undone; any other word is saved only if they say so.

use md_engine::Change;
use md_types::{DictionaryWord, LearnOffer};
use std::time::{Duration, Instant};

const SHOWN: Duration = Duration::from_secs(3);
/// To read both words and decide.
const ASKED: Duration = Duration::from_secs(6);

pub struct Offer {
    pub word: DictionaryWord,
    /// The words that were corrected, to know the same place again.
    pub was: String,
    asks: bool,
    added: bool,
    /// What is left of the time, which stands still under the pointer.
    left: Duration,
    since: Instant,
}

impl Offer {
    pub fn new(change: Change, now: Instant) -> Self {
        Self {
            word: change.word,
            was: change.was,
            asks: !change.is_sure,
            added: false,
            left: if change.is_sure { SHOWN } else { ASKED },
            since: now,
        }
    }

    /// `more` others wait for their turn.
    pub fn shown(&self, more: usize) -> LearnOffer {
        LearnOffer {
            heard: self.word.heard.clone(),
            word: self.word.write.clone(),
            asks: self.asks,
            added: self.added,
            more: u8::try_from(more).unwrap_or(u8::MAX),
        }
    }

    /// Whether it is saved if nobody says anything.
    pub fn saves_itself(&self) -> bool {
        !self.added && !self.asks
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

    fn change(is_sure: bool) -> Change {
        let word = DictionaryWord::default();
        let was = String::new();
        Change { word, is_sure, was }
    }

    #[test]
    fn a_word_that_may_be_meant_is_not_saved_by_itself() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut offer = Offer::new(change(false), began);
        assert!(offer.shown(0).asks && !offer.saves_itself());
        assert!(!offer.is_over(false, at(5900)));
        assert!(offer.is_over(false, at(6000)));
        let mut sure = Offer::new(change(true), began);
        assert!(sure.saves_itself());
        sure.add(began);
        assert!(!sure.saves_itself());
    }

    #[test]
    fn it_goes_after_three_seconds_away_from_the_pointer() {
        let began = Instant::now();
        let at = |ms| began + Duration::from_millis(ms);
        let mut offer = Offer::new(change(true), began);
        assert!(!offer.is_over(false, at(2000)));
        assert!(!offer.is_over(true, at(9000)), "it stands still");
        assert_eq!(offer.until(), at(10_000));
        assert!(!offer.is_over(false, at(9900)));
        assert!(offer.is_over(false, at(10_000)));

        let mut offer = Offer::new(change(true), began);
        offer.is_over(false, at(2900));
        offer.add(at(2950));
        assert!(offer.shown(2).added && !offer.is_over(false, at(5900)));
        assert_eq!(offer.shown(2).more, 2);
        assert!(offer.is_over(false, at(6000)));
    }
}
