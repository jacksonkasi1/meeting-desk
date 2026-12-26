//! Finds the points a person counted. A list needs a first and a second point
//! in order; a "then" counts only where it fills the gap between two numbers,
//! or names one thing after them. "Point one" asks for a list. "First" and
//! "1." do not, so there each point has to be one (see `points`).

use super::tasks::ACTIONS;
use super::{
    capital, core, ends_clause, is_sentence_end, named, points, questions, sentences, tasks,
};

const ORDINALS: &[&[&str]] = &[
    &["first", "firstly", "முதலாவது", "முதலில்", "पहला", "पहले"],
    &["second", "secondly", "இரண்டாவது", "दूसरा", "दूसरी"],
    &["third", "thirdly", "மூன்றாவது", "तीसरा", "तीसरी"],
    &["fourth", "fourthly", "நான்காவது", "நாலாவது", "चौथा", "चौथी"],
    &["fifth", "ஐந்தாவது", "पाँचवाँ", "पांचवां"],
    &["sixth", "ஆறாவது", "छठा"],
    &["seventh"],
    &["eighth"],
    &["ninth"],
    &["tenth"],
];
const CARDINALS: &[&str] = &[
    "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
];
/// "Point number one" and "the first thing".
const THINGS: &[&str] = &["point", "number", "step", "item", "task", "thing"];
/// What speech recognition writes for "point" before "number one". Each is a
/// word of its own too: "pile number one is coal" stays as it is.
const LIKE_POINT: &[&str] = &[
    "pile", "piles", "points", "pointer", "pointed", "pint", "pine", "pain", "paint", "print",
    "pond", "bind", "coin", "joint", "poin", "boint", "ploint",
];
/// And for the numbers after "number".
const LIKE_NUMBER: &[(&str, usize)] = &[("won", 1), ("to", 2), ("too", 2), ("tree", 3), ("for", 4)];
/// Before "point number two" they make it a part of the sentence.
#[rustfmt::skip]
const LEAD_IN: &[&str] = &[
    "the", "a", "an", "this", "that", "my", "your", "our", "their", "his", "her", "its", "to",
    "at", "on", "in", "of", "from", "for", "about", "with", "by", "under", "see", "is", "was",
    "are", "or", "like", "than", "between", "discuss", "read", "skip", "after", "before", "until",
];
/// Begin what is said about a point, so no sign has to stand between.
const SPEAKERS: &[&str] = &["i", "we", "you", "they", "please", "my", "our"];
/// Go on with "the first thing": "the first thing I like", "that matters".
const RELATIVE: &[&str] = &["i", "we", "you", "they", "he", "she", "that", "which", "to"];
#[rustfmt::skip]
const STATES: &[&str] = &[
    "not", "clear", "good", "bad", "fine", "ok", "okay", "done", "wrong", "right", "true",
    "important", "ready", "very", "really", "always", "already", "still", "better", "easy", "hard",
];

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sign {
    Number(usize),
    /// "Then": a point only between two others.
    Then,
    /// "Finally": the last one of a list there is.
    Last,
    Bullet,
}

struct Mark {
    sign: Sign,
    /// Its own words.
    from: usize,
    to: usize,
    /// Nobody says it without a list in mind.
    clear: bool,
}

pub fn laid_out(words: &[String]) -> String {
    let mut out = String::new();
    let mut from = 0;
    let mut at = 0;
    while at < words.len() {
        match line_break(words, at) {
            Some(sign) if at > from || !out.is_empty() => {
                out.push_str(&block(&words[from..at]));
                out.push_str(sign);
                at += 2;
                from = at;
            }
            _ => at += 1,
        }
    }
    out.push_str(&block(&words[from..]));
    out.trim_end().to_owned()
}

/// "New line" and "new paragraph", said by themselves.
fn line_break(words: &[String], at: usize) -> Option<&'static str> {
    let alone = begins_clause(words, at) && words.get(at + 1).is_some_and(|w| ends_clause(w));
    if !alone || core(&words[at]) != "new" {
        return None;
    }
    match &*core(&words[at + 1]) {
        "line" => Some("\n"),
        "paragraph" => Some("\n\n"),
        _ => None,
    }
}

fn begins_clause(words: &[String], at: usize) -> bool {
    at == 0
        || ends_clause(&words[at - 1])
        || core(&words[at - 1]) == "and" && (at == 1 || ends_clause(&words[at - 2]))
}

fn block(words: &[String]) -> String {
    let marks = marks(words);
    let list = numbered(words, &marks).or_else(|| bullets(&marks));
    list.and_then(|list| written(words, &list))
        .or_else(|| named::listed(words))
        .or_else(|| tasks::listed(words))
        .or_else(|| questions::listed(words))
        .unwrap_or_else(|| words.join(" "))
}

fn marks(words: &[String]) -> Vec<Mark> {
    let mut out = vec![];
    let mut at = 0;
    while at < words.len() {
        let found = if begins_clause(words, at) {
            mark(words, at)
        } else {
            unmarked_point(words, at)
        };
        match found {
            Some((sign, to)) => {
                let clear = is_clear(&words[at..to]);
                out.push(Mark {
                    sign,
                    from: at,
                    to,
                    clear,
                });
                at = to;
            }
            None => at += 1,
        }
    }
    out
}

/// "Point one" and "bullet point", but not "the first one" and "2.".
fn is_clear(mark: &[String]) -> bool {
    let is_ordinal = |w: &String| ORDINALS.iter().any(|all| all.contains(&&*core(w)));
    mark.len() > 1 && !mark.iter().any(is_ordinal)
}

fn mark(words: &[String], from: usize) -> Option<(Sign, usize)> {
    let word = |at: usize| words.get(at).map(|w| core(w)).unwrap_or_default();
    let is = |at: usize, all: &[&str]| all.contains(&&*word(at));
    let begins_sentence = from == 0 || is_sentence_end(&words[from - 1]);
    // "The first thing is that ..." begins with what follows.
    let after = |at: usize| at + usize::from(!ends_clause(&words[at - 1]) && is(at, &["is"]));
    // "Point one is clear" and "the first thing I like" are sentences.
    let is_told = |at: usize| {
        !ends_clause(&words[at - 1]) && is(at, &["is"]) && is(at + 1, STATES)
            || !ends_clause(&words[at - 1]) && is(at, &["was", "are", "has"])
    };

    if is(from, &["bullet", "next"]) && is(from + 1, &["point"]) {
        return Some((Sign::Bullet, after(from + 2)));
    }
    let at = from + usize::from(is(from, &["the"]));
    let ordinal = ORDINALS.iter().position(|all| is(at, all));
    let last = is(at, &["last", "final", "lastly", "finally"]);
    if ordinal.is_some() || last && begins_sentence {
        let sign = ordinal.map_or(Sign::Last, |n| Sign::Number(n + 1));
        if !ends_clause(&words[at]) {
            if is(at + 1, THINGS) || is(at + 1, &["one"]) {
                let open = !ends_clause(&words[at + 1]);
                if is_told(at + 2) || open && is(at + 2, RELATIVE) {
                    return None;
                }
                return Some((sign, after(at + 2)));
            }
            if is(at + 1, &["of"]) && is(at + 2, &["all"]) {
                return Some((sign, at + 3));
            }
        }
        let goes_on = is(at + 1, SPEAKERS) || is(at + 1, ACTIONS) && !is(at + 2, SPEAKERS);
        let clear = ends_clause(&words[at]) || word(at).ends_with("ly") || goes_on;
        return (clear && at == from).then_some((sign, at + 1));
    }
    let first = &words[from];
    let digits = first.strip_suffix(['.', ')']).and_then(|n| n.parse().ok());
    if let Some(n) = digits.filter(|n| (1..=20).contains(n)) {
        return Some((Sign::Number(n), from + 1));
    }
    if let Some(point) = heard_point(words, from + usize::from(is(from, &["the"]))) {
        return Some(point);
    }
    let mut at = from;
    while is(at, THINGS) && !ends_clause(&words[at]) {
        at += 1;
    }
    if at > from {
        let n = word(at);
        let spelled = CARDINALS.iter().position(|c| *c == n).map(|n| n + 1);
        let n = spelled.or_else(|| n.parse().ok().filter(|n| (1..=20).contains(n)))?;
        return (!is_told(at + 1)).then_some((Sign::Number(n), after(at + 1)));
    }
    if begins_sentence && is(from, &["then", "next", "after"]) {
        let to = if is(from, &["after"]) && is(from + 1, &["that"]) {
            from + 2
        } else if is(from, &["after"]) {
            return None;
        } else {
            from + 1
        };
        return Some((Sign::Then, to));
    }
    None
}

/// "Point number two", also when another word was heard for "point" or for the
/// number. Clear only if a pause or a new sentence follows.
fn heard_point(words: &[String], at: usize) -> Option<(Sign, usize)> {
    let [point, number, n] = words.get(at..at + 3)? else {
        return None;
    };
    let names_point = |w: &str| w == "point" || LIKE_POINT.contains(&w);
    if !names_point(&core(point)) || core(number) != "number" {
        return None;
    }
    if ends_clause(point) || ends_clause(number) {
        return None;
    }
    let to = at + 3;
    let follows = |w: &String| SPEAKERS.contains(&&*core(w));
    if !ends_clause(n) && !words.get(to).is_some_and(follows) {
        return None;
    }
    let n = core(n);
    let spelled = CARDINALS.iter().position(|c| *c == n).map(|n| n + 1);
    let alike = || LIKE_NUMBER.iter().find(|(w, _)| *w == n).map(|(_, n)| *n);
    let digits = || n.parse().ok().filter(|n| (1..=20).contains(n));
    let n = spelled.or_else(digits).or_else(alike)?;
    Some((Sign::Number(n), to))
}

/// The same with no sign before it, as speech recognition often leaves it out.
fn unmarked_point(words: &[String], at: usize) -> Option<(Sign, usize)> {
    let before = core(&words[at.checked_sub(1)?]);
    (!LEAD_IN.contains(&&*before))
        .then(|| heard_point(words, at))
        .flatten()
}

struct List<'a> {
    points: Vec<&'a Mark>,
    numbered: bool,
}

/// None unless every number from one on is there or was a "then".
fn numbered<'a>(words: &[String], marks: &'a [Mark]) -> Option<List<'a>> {
    let mut points: Vec<&Mark> = vec![];
    let mut between: Vec<&Mark> = vec![];
    for mark in marks {
        match mark.sign {
            Sign::Number(n) if points.is_empty() => {
                if n != 1 {
                    return None;
                }
                points.push(mark);
                between.clear();
            }
            Sign::Number(n) => {
                let missing = n.checked_sub(points.len() + 1)?;
                if missing > 0 {
                    if between.len() != missing {
                        return None;
                    }
                    points.append(&mut between);
                }
                points.push(mark);
                between.clear();
            }
            Sign::Then => between.push(mark),
            Sign::Last if !points.is_empty() => {
                points.push(mark);
                break;
            }
            Sign::Last | Sign::Bullet => {}
        }
    }
    let last = points.last().filter(|_| points.len() > 1)?;
    if last.sign != Sign::Last {
        let mut from = last.to;
        let is_list = last.clear || points[0].clear;
        let told = |to: usize| points::end(&words[from..to], is_list) < to - from;
        if between.first().is_some_and(|then| !told(then.from)) {
            from = between[0].from;
            for then in between {
                let end = sentence_end(words, then.to);
                if then.from != from || !points::is_last(&words[then.to..end]) {
                    break;
                }
                points.push(then);
                from = end;
            }
        }
    }
    (points.len() > 1).then_some(List {
        points,
        numbered: true,
    })
}

fn sentence_end(words: &[String], from: usize) -> usize {
    from + sentences(&words[from..]).first().map_or(0, |s| s.len())
}

fn bullets(marks: &[Mark]) -> Option<List<'_>> {
    let points: Vec<_> = marks.iter().filter(|m| m.sign == Sign::Bullet).collect();
    (points.len() > 1).then_some(List {
        points,
        numbered: false,
    })
}

/// None when a point has nothing in it, or is none.
fn written(words: &[String], list: &List) -> Option<String> {
    let mut points = vec![];
    let without_and = |from: usize, to: usize| {
        let joins = to > from && core(&words[to - 1]) == "and";
        &words[from..to - usize::from(joins)]
    };
    let clear = list.points[0].clear;
    let last = list.points.last()?.to;
    let end = last + points::end(&words[last..], clear);
    let intro = without_and(0, list.points[0].from).join(" ");
    for (n, point) in list.points.iter().enumerate() {
        let to = list.points.get(n + 1).map_or(end, |next| next.from);
        let point = without_and(point.to, to);
        if !clear && !points::is_point(point) {
            return None;
        }
        points.push(point.join(" "));
    }
    let list = in_lines(&intro, &points, list.numbered)?;
    Some(match &words[end..] {
        [] => list,
        after => format!("{list}\n\n{}", after.join(" ")),
    })
}

/// What introduces a list, and its points. None when a point has nothing in it.
pub(super) fn in_lines(intro: &str, points: &[String], numbered: bool) -> Option<String> {
    let signs = [',', ';', ':'];
    let mut lines = vec![];
    if !intro.is_empty() {
        let open = intro.trim_end_matches(signs);
        lines.push(if is_sentence_end(open) {
            open.to_owned()
        } else {
            format!("{open}:")
        });
    }
    for (n, text) in points.iter().enumerate() {
        let text = text.trim_end_matches(signs);
        if !text.chars().any(char::is_alphanumeric) {
            return None;
        }
        let sign = if numbered {
            format!("{}. ", n + 1)
        } else {
            "- ".into()
        };
        lines.push(sign + &capital(text));
    }
    Some(lines.join("\n"))
}
