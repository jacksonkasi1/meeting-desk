//! Whether something said is a point of a list. People also count while they
//! talk: "First, I think it works. Second, you see, it does not." Only what
//! has to be done and the names of things make a list.

use super::tasks::{self, ACTIONS, REFERS};
use super::{core, sentences};

const LONGEST: usize = 20;
const MOST_SENTENCES: usize = 2;
const LONGEST_NAME: usize = 7;
/// Of a name in a script whose verbs are not known here.
const LONGEST_FOREIGN: usize = 3;
/// Of what follows a last "then".
const LONGEST_THEN: usize = 3;

/// Begin an order, but not a task said in a sentence.
#[rustfmt::skip]
const ORDERS: &[&str] = &[
    "drink", "eat", "exercise", "learn", "listen", "look", "pray", "put", "run", "save", "sleep",
    "speak", "stop", "tag", "talk", "tell", "try", "turn", "type", "use", "wait", "wake", "walk",
    "watch", "write",
];
/// Say what somebody thinks or tells. Looked for anywhere in a sentence.
#[rustfmt::skip]
const TALK: &[&[&str]] = &[
    &["i", "think"], &["i", "feel"], &["i", "guess"], &["i", "mean"], &["i", "like"],
    &["i", "love"], &["i", "hope"], &["i", "believe"], &["i", "suppose"], &["i", "wonder"],
    &["i", "know"], &["i", "don't"], &["i", "didn't"], &["i", "can't"], &["i", "was"],
    &["i", "am", "not"], &["i'm", "not"], &["i", "said"], &["i", "saw"], &["i", "went"],
    &["you", "see"], &["you", "know"], &["it", "is"], &["it", "was"], &["it's"], &["it", "does"],
    &["it", "doesn't"], &["this", "is"], &["this", "was"], &["that", "is"], &["that", "was"],
    &["that's"], &["there", "is"], &["there", "are"], &["there", "was"], &["there", "were"],
    &["we", "were"], &["they", "are"], &["they", "were"], &["he", "was"], &["she", "was"],
    &["no", "no"], &["don't", "know"], &["what", "is"], &["kind", "of"], &["sort", "of"],
];
/// "I'm talking" is talk, "I'm going to call" is a plan.
const I_AM: &[&[&str]] = &[&["i", "am"], &["i'm"]];
/// In none of the names of things.
#[rustfmt::skip]
const NO_NAME: &[&str] = &[
    "i", "i'm", "i've", "i'll", "i'd", "we", "you", "he", "she", "it", "they", "there", "this",
    "that", "these", "those", "who", "which", "what", "when", "where", "why", "how", "if",
    "because", "but", "so", "not", "nobody", "nothing", "everybody", "everyone", "everything",
    "somebody", "someone", "something", "is", "are", "was", "were", "be", "been", "has", "have",
    "had", "do", "does", "did", "will", "would", "can", "could", "should", "must", "may", "might",
    "can't", "don't", "doesn't", "didn't", "won't", "isn't", "wasn't", "went", "came", "comes",
    "got", "gets", "gave", "took", "made", "makes", "said", "says", "saw", "left", "ran", "knew",
    "thought", "felt", "think", "know", "feel", "mean", "want", "wants", "need", "needs", "seems",
    "looks", "likes", "loves", "works", "goes", "went", "began", "became", "fell", "rose", "met",
    "maybe", "perhaps", "honestly", "actually", "really", "well", "yes", "no", "okay", "ok",
    "sorry", "thanks", "thank", "hello", "hi", "even", "just", "of course", "later", "again",
    "never", "always", "please", "exactly", "sure", "good", "great", "bad", "fine", "nice",
];
const BEFORE_THING: &[&str] = &[
    "a", "an", "the", "some", "my", "our", "your", "another", "other", "two", "three", "many",
];
const HAPPENED: &[&str] = &[
    "been",
    "done",
    "gone",
    "seen",
    "had",
    "forgotten",
    "finished",
    "decided",
    "heard",
    "tried",
];

/// Only what a person said to be a point can be one: nothing that is talk.
pub fn is_point(words: &[String]) -> bool {
    let all = sentences(words);
    let short = all.iter().all(|s| s.len() <= LONGEST) && all.len() <= MOST_SENTENCES;
    short && !all.iter().any(|s| is_talk(s)) && all.first().is_some_and(|s| is_thing(s))
}

/// The same for the lines of a list somebody else has made of prose.
pub fn are_points<'a>(mut lines: impl Iterator<Item = &'a str>) -> bool {
    lines.all(|line| {
        let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
        is_point(&words)
    })
}

/// How many words of the last point belong to it. What is told after it does
/// not.
pub fn end(words: &[String], clear: bool) -> usize {
    let all = sentences(words);
    let goes_on = |(n, sentence): &(usize, &&[String])| {
        *n == 0 || !is_talk(sentence) && (clear || *n < MOST_SENTENCES)
    };
    let own = all.iter().enumerate().take_while(goes_on);
    own.map(|(_, sentence)| sentence.len()).sum()
}

/// Whether "dinner", after "then", ends a list somebody has counted.
pub fn is_last(words: &[String]) -> bool {
    let refers = |w: &String| REFERS.contains(&&*core(w)) || core(w) == "that";
    words.len() <= LONGEST_THEN && !words.iter().any(refers) && is_point(words)
}

pub fn is_talk(sentence: &[String]) -> bool {
    let words: Vec<String> = sentence.iter().map(|w| plain(w)).collect();
    let has = |at: usize, all: &[&[&str]]| {
        let starts = |said: &&[&str]| {
            let here = words.get(at..at + said.len());
            here.is_some_and(|here| here.iter().zip(*said).all(|(a, b)| a == b))
        };
        all.iter().find(|said| starts(said)).map(|said| said.len())
    };
    sentence.last().is_some_and(|w| w.ends_with('?'))
        || (0..words.len()).any(|at| {
            let plan = |used: usize| words.get(at + used).is_some_and(|w| w == "going");
            has(at, TALK).is_some() || has(at, I_AM).is_some_and(|used| !plan(used))
        })
}

fn is_thing(sentence: &[String]) -> bool {
    let words = &sentence[tasks::lead(sentence)..];
    let said: Vec<String> = words.iter().map(|w| plain(w)).collect();
    tasks::task(sentence).is_some() || is_order(&said) || is_ahead(&said) || is_name(&said)
}

/// "Call Asha", but not "Work is fine" and "Plan failed".
fn is_order(words: &[String]) -> bool {
    let polite = words.first().is_some_and(|w| w == "please");
    let words = &words[usize::from(polite)..];
    let acts = |w: &String| ACTIONS.contains(&&**w) || ORDERS.contains(&&**w) || w == "have";
    let is_told =
        |w: &String| matches!(&**w, "is" | "was" | "are" | "were" | "has" | "had") || happened(w);
    words.first().is_some_and(acts) && !words.get(1).is_some_and(is_told)
}

/// "I have some work" and "we need a date".
fn is_ahead(words: &[String]) -> bool {
    let [who, has, thing, rest @ ..] = words else {
        return false;
    };
    let known = matches!(&**who, "i" | "we") && matches!(&**has, "have" | "need");
    let one = rest.is_empty() && !HAPPENED.contains(&&**thing) && !NO_NAME.contains(&&**thing);
    known && (BEFORE_THING.contains(&&**thing) || one && !happened(thing))
}

fn is_name(words: &[String]) -> bool {
    let foreign = words.iter().any(|w| !w.is_ascii());
    let longest = if foreign {
        LONGEST_FOREIGN
    } else {
        LONGEST_NAME
    };
    let is_said = |at: usize| {
        // "The updated plan" is a thing, "prices increased" tells something.
        let next = words.get(at + 1).map(String::as_str);
        let ends = matches!(
            next,
            None | Some("in" | "on" | "at" | "by" | "to" | "a" | "the" | "from")
        );
        at > 0 && ends && happened(&words[at])
    };
    (1..=longest).contains(&words.len())
        && !words.iter().any(|w| NO_NAME.contains(&&**w))
        && !(0..words.len()).any(is_said)
}

fn happened(word: &str) -> bool {
    word.len() > 4 && word.ends_with("ed")
}

fn plain(word: &str) -> String {
    core(word).replace('’', "'")
}
