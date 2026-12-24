//! Which meetings a question is about.

use super::request::{appears, words, Request};
use md_store::{LibraryEntry, Store};
use md_types::*;
use std::collections::HashMap;

const DAY_MS: i64 = 24 * 60 * 60 * 1000;

pub struct Reach {
    /// All a question may reach, newest first.
    pub all: Vec<LibraryEntry>,
    /// The one a person looks at, or the only one there is.
    pub this: Option<LibraryEntry>,
    /// Those named by their titles or a time, if any.
    pub named: Vec<LibraryEntry>,
    pub everything: bool,
    /// A time was named, such as "last week".
    pub timed: bool,
}

impl Reach {
    /// `running` is the meeting being recorded, which "this meeting" means
    /// when no other is open.
    pub fn new(
        store: &Store,
        ask: &AssistantAsk,
        request: &Request,
        running: Option<&str>,
    ) -> Result<Self> {
        let all = store.meetings_in(&ask.scope)?;
        let looked_at = ask.focus.as_ref().map(|f| f.meeting_id.as_str());
        let looked_at = looked_at.or(running.filter(|_| ask.scope == AssistantScope::All));
        let this = match (looked_at, all.as_slice()) {
            (Some(id), _) => match all.iter().find(|e| e.meeting_id == id) {
                Some(found) => Some(found.clone()),
                None => one(store, id)?,
            },
            (None, [only]) => Some(only.clone()),
            _ => None,
        };
        let named = named(&all, request, crate::retention::now_ms());
        Ok(Self {
            named,
            this,
            timed: period(request, crate::retention::now_ms()).is_some(),
            everything: ask.scope == AssistantScope::All,
            all,
        })
    }

    /// The one meeting something should happen to: the only one named, unless
    /// a person says "this", or else the one looked at.
    pub fn target(&self, request: &Request) -> Option<&LibraryEntry> {
        match self.named.as_slice() {
            [only] if !says_this(request) => Some(only),
            _ => self.this.as_ref(),
        }
    }

    /// What to read for an answer.
    pub fn to_read(&self, request: &Request) -> &[LibraryEntry] {
        if says_this(request) {
            if let Some(this) = &self.this {
                return std::slice::from_ref(this);
            }
        }
        if self.named.is_empty() {
            &self.all
        } else {
            &self.named
        }
    }
}

pub fn one(store: &Store, id: &str) -> Result<Option<LibraryEntry>> {
    let ids = vec![id.to_owned()];
    let found = store.meetings_in(&AssistantScope::Meetings { ids })?;
    Ok(found.into_iter().next())
}

pub fn says_this(request: &Request) -> bool {
    request.has(&[
        "this meeting",
        "this recording",
        "this call",
        "current meeting",
        "இந்த மீட்டிங்",
        "இந்த கூட்ட",
        "இந்தக் கூட்ட",
        "இந்த சந்திப்ப",
        "इस मीटिंग",
        "इस बैठक",
    ])
}

/// Words that are in many titles and name none of them.
pub const COMMON: &[&str] = &[
    "meeting",
    "meetings",
    "call",
    "calls",
    "the",
    "and",
    "for",
    "with",
    "about",
    "new",
    "our",
    "review",
    "discussion",
    "weekly",
    "monthly",
    "daily",
    "sync",
    "recording",
    "from",
    "plan",
    "update",
    "team",
    "minutes",
    "notes",
    "summary",
    "மீட்டிங்",
    "கூட்டம்",
    "मीटिंग",
    "बैठक",
];

fn named(all: &[LibraryEntry], request: &Request, now: i64) -> Vec<LibraryEntry> {
    let by_time = period(request, now);
    let in_time =
        |e: &&LibraryEntry| by_time.is_none_or(|(from, to)| (from..to).contains(&e.created_at_ms));
    let telling: Vec<Vec<String>> = all.iter().map(|e| telling_words(&e.title)).collect();
    let mut often: HashMap<&str, usize> = HashMap::new();
    for title in &telling {
        title.iter().for_each(|w| *often.entry(w).or_default() += 1);
    }
    let by_title = |(e, title): (&LibraryEntry, &Vec<String>)| {
        if request.gives(&e.title) && !title.is_empty() {
            return true;
        }
        let said: Vec<_> = title.iter().filter(|w| request.gives(w)).collect();
        // One word is enough when no other title has it and it is most of the
        // title.
        said.len() >= 2 && said.len() * 2 >= title.len()
            || said.len() == 1
                && title.len() <= 2
                && often.get(said[0].as_str()).is_some_and(|n| *n <= 3)
    };
    let titled: Vec<LibraryEntry> = all
        .iter()
        .zip(&telling)
        .filter(|pair| by_title(*pair))
        .map(|(e, _)| e.clone())
        .collect();
    let timed: Vec<_> = titled.iter().filter(in_time).cloned().collect();
    match (titled.is_empty(), by_time) {
        (false, _) if timed.is_empty() => titled,
        (false, _) => timed,
        (true, Some(_)) => all.iter().filter(in_time).cloned().collect(),
        (true, None) => vec![],
    }
}

fn telling_words(title: &str) -> Vec<String> {
    let mut found = words(title);
    found.retain(|w| {
        w.chars().count() > 2
            && !COMMON.contains(&w.as_str())
            && !w.chars().all(|c| c.is_ascii_digit())
    });
    found
}

/// The meeting whose title fits best, for "open the rent meeting".
pub fn best_title<'a>(all: &'a [LibraryEntry], request: &Request) -> Option<&'a LibraryEntry> {
    let score = |e: &LibraryEntry| {
        let title = telling_words(&e.title);
        let said = title.iter().filter(|w| appears(w, &request.text)).count();
        (said * 100).checked_div(title.len()).unwrap_or(0) + said
    };
    // The first of equals is the newest.
    let mut best: Option<(&LibraryEntry, usize)> = None;
    for entry in all {
        let score = score(entry);
        if score > best.map_or(0, |(_, s)| s) {
            best = Some((entry, score));
        }
    }
    best.map(|(e, _)| e)
}

/// "Yesterday", "last week" and the like. Weeks begin on Monday.
fn period(request: &Request, now: i64) -> Option<(i64, i64)> {
    let today = crate::text::start_of_day(now);
    // 1970 began on a Thursday. Half a day keeps clear of changes of the clock.
    let weekday = ((today + DAY_MS / 2).div_euclid(DAY_MS) + 3).rem_euclid(7);
    let monday = today - weekday * DAY_MS;
    let later = now + DAY_MS;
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
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, days_ago: i64) -> LibraryEntry {
        LibraryEntry {
            meeting_id: title.into(),
            title: title.into(),
            folder: None,
            created_at_ms: crate::retention::now_ms() - days_ago * DAY_MS,
            about: String::new(),
        }
    }

    fn found(all: &[LibraryEntry], text: &str) -> Vec<String> {
        let now = crate::retention::now_ms();
        let found = named(all, &Request::new(text), now);
        found.into_iter().map(|e| e.title).collect()
    }

    #[test]
    fn meetings_are_named_by_title_or_time() {
        let all = [
            entry("Coimbatore branch launch", 0),
            entry("Budget review", 1),
            entry("Weekly meeting", 30),
            entry("Rent for the Chennai office", 30),
        ];
        assert_eq!(
            found(&all, "What about the Coimbatore launch?"),
            ["Coimbatore branch launch"]
        );
        assert_eq!(
            found(&all, "compare the budget review with the Chennai rent").len(),
            2
        );
        assert_eq!(
            found(&all, "What was decided in our weekly meeting?"),
            [""; 0]
        );
        assert_eq!(
            found(&all, "What was said today?"),
            ["Coimbatore branch launch"]
        );
        assert_eq!(found(&all, "நேற்று என்ன முடிவு?"), ["Budget review"]);
        assert_eq!(found(&all, "Who is the owner?"), [""; 0]);
        let r = Request::new("open the rent meeting");
        assert_eq!(
            best_title(&all, &r).unwrap().title,
            "Rent for the Chennai office"
        );
        assert!(best_title(&all, &Request::new("open something")).is_none());
    }
}
