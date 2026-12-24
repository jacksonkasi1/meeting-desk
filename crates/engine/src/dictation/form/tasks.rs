//! Tasks said one after another without counting them: "I have to pay the
//! rent. I need to call Asha. Tomorrow I must book the room." Three neighbours
//! that each say what somebody has to do become a list. Everybody talks about
//! what must be, so a sentence counts only if all of its beginning is known.

use super::lists::in_lines;
use super::{core, ends_clause, sentences};

const FEWEST: usize = 3;
/// A longer sentence tells something.
const LONGEST: usize = 28;

/// Order without a number, which the list shows, and what only fills a pause.
const ORDER: &[&[&str]] = &[
    &["okay", "so"],
    &["ok", "so"],
    &["okay"],
    &["ok"],
    &["and"],
    &["then"],
    &["next"],
    &["after", "that"],
    &["first"],
    &["finally"],
    &["lastly"],
];
const TIME: &[&str] = &["today", "tomorrow", "tonight", "later", "also", "now"];
const DAYS: &[&str] = &[
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
    "week",
    "month",
    "morning",
    "afternoon",
    "evening",
    "night",
    "noon",
    "weekend",
    "lunch",
    "tomorrow",
    "today",
];
const BEFORE_DAYS: &[&str] = &["on", "by", "before", "after", "in", "this", "next", "at"];

/// Said between the subject and what is to be done.
const BESIDE: &[&str] = &["also", "still", "just", "really", "then"];

/// Somebody has no choice.
const STRONG: &[&[&str]] = &[
    &["have", "to"],
    &["has", "to"],
    &["have", "got", "to"],
    &["has", "got", "to"],
    &["need", "to"],
    &["needs", "to"],
    &["must"],
];
/// Plans and wishes, which people also talk about without a task in mind.
const WEAK: &[&[&str]] = &[
    &["should"],
    &["want", "to"],
    &["would", "like", "to"],
    &["plan", "to"],
    &["am", "going", "to"],
    &["are", "going", "to"],
    &["will"],
];
const REMINDERS: &[&[&str]] = &[&["remember", "to"], &["don't", "forget", "to"]];

/// What tasks are usually about.
#[rustfmt::skip]
pub(super) const ACTIONS: &[&str] = &[
    "add", "announce", "apply", "approve", "arrange", "ask", "assign", "attend", "book", "bring",
    "build", "buy", "call", "cancel", "change", "charge", "check", "claim", "clean", "close",
    "collect", "complete", "confirm", "contact", "cook", "copy", "create", "delete", "deliver",
    "deploy", "design", "develop", "discuss", "do", "document", "download", "draft", "drop",
    "edit", "email", "feed", "fill", "finalize", "find", "finish", "fix", "get", "go", "hire",
    "implement", "install", "integrate", "invite", "launch", "mail", "make", "measure", "meet",
    "merge", "message", "move", "open", "order", "organise", "organize", "pack", "paint", "pay",
    "pick", "plan", "post", "prepare", "present", "print", "publish", "push", "read", "record",
    "register", "release", "remind", "renew", "repair", "replace", "reply", "return", "review",
    "schedule", "sell", "send", "set", "share", "ship", "sign", "sort", "start", "study",
    "submit", "switch", "take", "test", "transfer", "translate", "travel", "update", "upload",
    "visit", "wash", "water", "work", "write",
];
/// "The report has to be sent." Regular ones are found by their verb.
const DONE: &[&str] = &[
    "bought", "brought", "built", "done", "made", "met", "paid", "ready", "sent", "sold", "taken",
    "written",
];
/// "I have to say" is no task.
#[rustfmt::skip]
const SPEAKING: &[&str] = &[
    "accept", "admit", "agree", "apologise", "apologize", "assume", "be", "believe", "confess",
    "congratulate", "emphasise", "emphasize", "feel", "guess", "have", "hope", "imagine", "know",
    "laugh", "like", "love", "mention", "not", "never", "always", "point", "realise", "realize",
    "say", "see", "smile", "stress", "suppose", "tell", "thank", "think", "understand", "warn",
    "wonder",
];
/// The task is about what was said before, so the sentences belong together.
pub(super) const REFERS: &[&str] = &["it", "them", "him", "her"];
/// "We have to share more" is a wish for how things should be.
const VAGUE: &[&str] = &[
    "more",
    "less",
    "better",
    "faster",
    "harder",
    "together",
    "out",
    "now",
    "again",
    "things",
    "something",
    "everything",
    "sure",
    "care",
    "love",
    "peace",
];
/// Not who has to do something, or what has to be done.
#[rustfmt::skip]
const NO_SUBJECT: &[&str] = &[
    "it", "that", "this", "there", "they", "he", "she", "who", "what", "which", "one", "people",
    "everyone", "everybody", "someone", "somebody", "nobody", "if", "when", "while", "because",
    "why", "how", "where", "but", "so", "think", "know", "said", "says", "say", "feel", "or",
    "life", "is", "was", "are", "were", "than", "as", "you", "i", "we",
];
/// Always, not next.
const ROUTINE: &[&str] = &["always", "never", "usually", "every", "often", "sometimes"];
const ADDRESSED: &[&str] = &["you", "your", "yours"];
/// Letters begin or end like this, and stay letters.
const GREETINGS: &[&str] = &["hi", "hello", "hey", "dear"];
const FAREWELLS: &[&str] = &["thanks", "thank", "regards", "sincerely", "cheers", "yours"];
const FAREWELL_PAIRS: &[[&str; 2]] = &[
    ["best", "regards"],
    ["kind", "regards"],
    ["warm", "regards"],
    ["best", "wishes"],
    ["see", "you"],
    ["let", "me"],
    ["good", "morning"],
    ["good", "afternoon"],
    ["good", "evening"],
];

pub fn listed(words: &[String]) -> Option<String> {
    // "My plans: I have to pay the rent."
    let all: Vec<&[String]> = sentences(words)
        .into_iter()
        .flat_map(|s| s.split_inclusive(|w| w.ends_with(':')))
        .collect();
    if all.iter().any(|s| is_of_a_letter(s)) {
        return None;
    }
    // Where the longest run begins and what is in it.
    let mut best: (usize, usize, Vec<&[String]>) = (0, 0, vec![]);
    let mut at = 0;
    while at < all.len() {
        let mut points = vec![];
        let mut to = at;
        while let Some(found) = all.get(to).and_then(|s| tasks(s)) {
            points.extend(found);
            to += 1;
        }
        if points.len() > best.2.len() {
            best = (at, to, points);
        }
        at = to + 1;
    }
    let (from, to, points) = best;
    let around = from + all.len() - to;
    // Tasks in the middle of much else are a part of what is told.
    if points.len() < FEWEST || around > points.len() {
        return None;
    }
    let points: Vec<String> = points.iter().map(|p| p.join(" ")).collect();
    let list = in_lines(&all[..from].concat().join(" "), &points, true)?;
    let after = all[to..].concat().join(" ");
    Some(if after.is_empty() {
        list
    } else {
        format!("{list}\n\n{after}")
    })
}

fn is_of_a_letter(sentence: &[String]) -> bool {
    let first = core(&sentence[0]);
    let second = sentence.get(1).map(|w| core(w)).unwrap_or_default();
    GREETINGS.contains(&&*first)
        || FAREWELLS.contains(&&*first)
        || FAREWELL_PAIRS.contains(&[&*first, &*second])
}

/// One sentence may hold several, with commas between them. None unless all
/// of it is tasks.
fn tasks(sentence: &[String]) -> Option<Vec<&[String]>> {
    if sentence.last()?.ends_with(['?', '!']) {
        return None;
    }
    let all = |parts: Vec<_>| parts.into_iter().map(task).collect::<Option<Vec<_>>>();
    all(parts(sentence, true))
        .or_else(|| all(parts(sentence, false)))
        .or_else(|| Some(vec![task(sentence)?]))
}

/// What stands between commas, and with `joined` also around an "and" that
/// begins a new task: "I have to pay the rent and I must call Asha". "Tomorrow,
/// I have to" is one part.
fn parts(sentence: &[String], joined: bool) -> Vec<&[String]> {
    let mut out = vec![];
    let mut from = 0;
    for (at, word) in sentence.iter().enumerate() {
        let part = &sentence[from..=at];
        let after = &sentence[at + 1..];
        let comma = word.ends_with([',', ';']);
        let and = || {
            let to = after.iter().position(|w| w.ends_with([',', ';']));
            let next = &after[..to.map_or(after.len(), |to| to + 1)];
            joined && begins(after, &["and"]) && task(next).is_some()
        };
        let whole = lead(part) < part.len();
        if after.is_empty() || whole && (comma || and()) {
            out.push(part);
            from = at + 1;
        }
    }
    out
}

/// The sentence without "and then", if it says what has to be done.
pub(super) fn task(words: &[String]) -> Option<&[String]> {
    if words.is_empty() || words.len() > LONGEST {
        return None;
    }
    let from = order(words);
    let words = &words[from..];
    in_english(words)
        .or_else(|| in_tamil(words))
        .or_else(|| in_hindi(words))
        .map(|()| words)
}

fn begins(words: &[String], with: &[&str]) -> bool {
    words.len() >= with.len() && words.iter().zip(with).all(|(w, k)| plain(w) == *k)
}

/// As [`core`], with the apostrophe most engines write.
fn plain(word: &str) -> String {
    core(word).replace('’', "'")
}

fn longest(words: &[String], of: &[&[&str]]) -> usize {
    let fitting = of.iter().filter(|o| begins(words, o));
    fitting.map(|o| o.len()).max().unwrap_or(0)
}

fn order(words: &[String]) -> usize {
    let mut at = 0;
    loop {
        match longest(&words[at..], ORDER) {
            0 => return at,
            // "Next week" says when.
            _ if begins(&words[at..], &["next"])
                && words
                    .get(at + 1)
                    .is_some_and(|w| DAYS.contains(&&*plain(w))) =>
            {
                return at
            }
            n => at += n,
        }
    }
}

/// How many words only say when.
pub(super) fn lead(words: &[String]) -> usize {
    let is = |at: usize, all: &[&str]| words.get(at).is_some_and(|w| all.contains(&&*plain(w)));
    let mut at = order(words);
    loop {
        at += if is(at, TIME) {
            1
        } else if is(at, BEFORE_DAYS) && is(at + 1, DAYS) {
            2
        } else if is(at, BEFORE_DAYS) && is(at + 1, &["the", "this", "next"]) && is(at + 2, DAYS) {
            3
        } else {
            return at;
        };
    }
}

fn in_english(words: &[String]) -> Option<()> {
    let is = |at: usize, all: &[&str]| words.get(at).is_some_and(|w| all.contains(&&*plain(w)));
    let any = |all: &[&str]| words.iter().any(|w| all.contains(&&*plain(w)));
    if any(ROUTINE) {
        return None;
    }
    let from = lead(words);
    let at = from + usize::from(is(from, &["please"]));
    let reminder = longest(&words[at..], REMINDERS);
    if reminder > 0 {
        return is_something(words, at + reminder).then_some(());
    }

    // Who, or what.
    let rest = &words[from..];
    let (subject, shortened) = match &*plain(rest.first()?) {
        "i" | "we" | "you" => (1, None),
        "i'll" | "we'll" => (1, Some("will")),
        "i'm" | "we're" => (1, Some("going")),
        "i've" | "we've" => (1, Some("have")),
        "i'd" | "we'd" => (1, Some("like")),
        _ => (named(rest)?, None),
    };
    let mut at = from + subject;
    while is(at, BESIDE) {
        at += 1;
    }
    let after = &words[at..];
    let (length, strong) = match shortened {
        None => match longest(after, STRONG) {
            0 => (longest(after, WEAK), false),
            n => (n, true),
        },
        // "I'll" is all of it.
        Some("will") => (0, false),
        Some("going") => (longest(after, &[&["going", "to"]]), false),
        Some("have") => (longest(after, &[&["to"], &["got", "to"]]), true),
        Some(_) => (longest(after, &[&["like", "to"]]), false),
    };
    if length == 0 && shortened != Some("will") {
        return None;
    }
    let mut verb = at + length;
    while is(verb, BESIDE) {
        verb += 1;
    }
    let first = plain(&rest[0]);
    let mine = first == "i" || first.starts_with("i'");
    let ours = first == "we" || first.starts_with("we'");
    // A promise or an answer to somebody is a message, not a note.
    if (mine || ours) && any(ADDRESSED) {
        return None;
    }
    let done = is(verb, &["be"]) && words.get(verb + 1).is_some_and(|w| is_done(&plain(w)));
    let acts = is(verb, ACTIONS) && is_something(words, verb);
    let fits = if mine && strong {
        done || acts || !is(verb, SPEAKING) && is_something(words, verb)
    } else if mine || ours {
        done || acts
    } else {
        // "The state must build houses" is an opinion, "Asha must call" is not.
        strong_or_should(after) && (done || acts && subject == 1)
    };
    fits.then_some(())
}

/// "You will" and "Asha wants to" say what happens, not what has to.
fn strong_or_should(words: &[String]) -> bool {
    longest(words, STRONG) > 0 || begins(words, &["should"])
}

/// The words of a subject such as "the tax report" or "Asha".
fn named(words: &[String]) -> Option<usize> {
    let ends = |at: usize| {
        let after = &words[at..];
        longest(after, STRONG) > 0 || begins(after, &["should"])
    };
    let length = (1..words.len().min(6)).find(|at| ends(*at))?;
    let subject = &words[..length];
    let alone = length == 1;
    let known = |w: &String| {
        let w = plain(w);
        // "This report" is one, "this" is not.
        let points = matches!(&*w, "this" | "that") && !alone;
        !NO_SUBJECT.contains(&&*w) || points
    };
    let whole = subject.iter().all(|w| !w.ends_with([',', ';', ':']));
    (whole && subject.iter().all(known)).then_some(length)
}

fn is_done(word: &str) -> bool {
    let regular = |end: &str, add: &str| {
        word.strip_suffix(end)
            .is_some_and(|stem| ACTIONS.contains(&&*format!("{stem}{add}")))
    };
    DONE.contains(&word)
        || regular("ed", "")
        || regular("ed", "e")
        || regular("ied", "y")
        || word == "shipped"
        || word == "planned"
}

/// A verb and what it is about: more than "I have to go", and not "send it".
/// "Work on the plan" is about something too.
fn is_something(words: &[String], verb: usize) -> bool {
    let Some(next) = words.get(verb + 1) else {
        return false;
    };
    // "That report" is something, "that" is not.
    let word = plain(next);
    let last = verb + 2 == words.len() || ends_clause(next);
    !REFERS.contains(&&*word)
        && !VAGUE.contains(&&*word)
        && !(last && matches!(&*word, "this" | "that"))
}

/// "…-ணும்" and "… வேண்டும்" after a verb: has to be done. "வேணும்" by itself
/// is a wish for a thing.
fn in_tamil(words: &[String]) -> Option<()> {
    let last = core(words.last()?);
    let before = words.len().checked_sub(2).map(|at| core(&words[at]))?;
    let no_task = ["இருக்க", "சொல்ல", "நினைக்க"];
    let is_no_task = |w: &str| no_task.iter().any(|n| w.starts_with(n));
    let joined = last.ends_with("ணும்") && last != "வேணும்" && !is_no_task(&last);
    let apart =
        last == "வேண்டும்" && before.ends_with(['க', 'ய', 'ட', 'ல', 'ச']) && !is_no_task(&before);
    (joined || apart && words.len() > 2).then_some(())
}

/// "मुझे … करना है": I have to do it.
fn in_hindi(words: &[String]) -> Option<()> {
    let at = |back: usize| words.len().checked_sub(back).map(|n| core(&words[n]));
    let when = ["आज", "कल", "फिर", "और", "परसों"];
    let first = words
        .iter()
        .map(|w| core(w))
        .find(|w| !when.contains(&&**w))?;
    let (verb, last) = (at(2)?, at(1)?);
    let must = matches!(&*last, "है" | "हैं" | "होगा" | "होगी" | "चाहिए");
    let no_task = ["कहना", "बोलना", "होना", "रहना", "बताना"].contains(&&*verb);
    let infinitive = verb.ends_with("ना") || verb.ends_with("नी") || verb.ends_with("ने");
    let mine = matches!(&*first, "मुझे" | "हमें" | "मुझको");
    (mine && must && infinitive && !no_task && words.len() > 3).then_some(())
}
