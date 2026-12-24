//! Pauses between attempts when the trouble is not about one meeting, so that
//! neither the Mac nor the person is bothered with every one of them.

use std::time::{Duration, Instant};

pub(super) const FIRST_DELAY: Duration = Duration::from_secs(30);
const LONGEST_DELAY: Duration = Duration::from_secs(15 * 60);

/// A model and whether it uses the GPU.
pub(super) type Choice = (String, bool);

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Trouble {
    /// This model could not be loaded.
    Model(Choice),
    /// Nothing can be saved.
    Storage,
}

pub(super) struct Rest {
    trouble: Trouble,
    until: Instant,
    delay: Duration,
    /// The person knows. Once is enough until it works again.
    told: bool,
}

impl Rest {
    /// Each time it is the same trouble, the pause is twice as long.
    pub fn after(last: Option<&Rest>, trouble: Trouble, first: Duration, now: Instant) -> Self {
        let last = last.filter(|l| l.trouble == trouble);
        let delay = last.map_or(first, |l| (l.delay * 2).min(LONGEST_DELAY));
        Self {
            trouble,
            until: now + delay,
            delay,
            told: last.is_some_and(|l| l.told),
        }
    }

    /// Returns whether the person has to be told now.
    pub fn tell(&mut self) -> bool {
        !std::mem::replace(&mut self.told, true)
    }

    pub fn is_about_storage(&self) -> bool {
        self.trouble == Trouble::Storage
    }

    /// Whether a summary has to wait. One a person asked for is tried even
    /// with a model that failed, to tell them why; another model at once.
    pub fn holds_back(&self, asked: bool, chosen: &Choice, now: Instant) -> bool {
        let concerned = match &self.trouble {
            Trouble::Model(model) => !asked && model == chosen,
            Trouble::Storage => true,
        };
        concerned && now < self.until
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pauses_grow_to_a_bound_and_concern_only_what_failed() {
        let now = Instant::now();
        let small: Choice = ("small".into(), true);
        let large: Choice = ("large".into(), true);
        let trouble = Trouble::Model(large.clone());
        let mut rest = Rest::after(None, trouble.clone(), FIRST_DELAY, now);
        assert!(rest.tell());
        assert!(rest.holds_back(false, &large, now));
        assert!(!rest.holds_back(true, &large, now));
        assert!(!rest.holds_back(false, &small, now));
        assert!(!rest.holds_back(false, &large, now + FIRST_DELAY));

        let mut last = FIRST_DELAY;
        for _ in 0..20 {
            rest = Rest::after(Some(&rest), trouble.clone(), FIRST_DELAY, now);
            assert!(rest.delay >= last && !rest.tell());
            last = rest.delay;
        }
        assert_eq!(last, LONGEST_DELAY);

        let mut rest = Rest::after(Some(&rest), Trouble::Storage, FIRST_DELAY, now);
        assert_eq!(rest.delay, FIRST_DELAY);
        assert!(rest.tell());
        assert!(rest.holds_back(true, &small, now));
    }
}
