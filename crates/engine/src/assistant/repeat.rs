//! "Once again, do it", and "yes" to changes that wait for a click.

use super::kind;
use super::request::Request;
use md_types::*;

const AGAIN: &[&str] = &[
    "again",
    "redo",
    "retry",
    "repeat",
    "once more",
    "one more time",
    "மீண்டும்",
    "மறுபடி",
    "திரும்ப",
    "இன்னொரு முறை",
    "फिर से",
    "दोबारा",
    "एक बार और",
];

/// May stand beside those without adding anything.
const BESIDE: &[&str] = &[
    "again", "redo", "retry", "repeat", "once", "more", "one", "time", "try", "do", "it", "that",
    "this", "the", "same", "thing", "request", "run", "please", "ok", "okay", "yes", "no", "now",
    "and", "can", "could", "you", "just", "all", "answer",
];
const BESIDE_OTHER: &[&str] = &[
    "மீண்டும்",
    "மறுபடி",
    "திரும்ப",
    "இன்னொரு",
    "முறை",
    "ஒரு",
    "செய்",
    "பண்ணு",
    "பண்ண",
    "அதை",
    "இதை",
    "फिर",
    "से",
    "दोबारा",
    "एक",
    "बार",
    "और",
    "करो",
    "कर",
    "करें",
    "वही",
    "इसे",
    "उसे",
];

fn only_repeats(r: &Request) -> bool {
    r.has(AGAIN)
        && r.words().count() <= 8
        && r.words().all(|w| {
            BESIDE.contains(&w) || !w.is_ascii() && BESIDE_OTHER.iter().any(|b| w.starts_with(b))
        })
}

/// The last request that said something. What came after it is taken out of
/// the conversation, so that it is seen as it was the first time.
pub fn meant(r: &Request, earlier: &mut Vec<AssistantMessage>) -> Option<Request> {
    if !only_repeats(r) {
        return None;
    }
    let (at, before) = earlier.iter().enumerate().rev().find_map(|(at, m)| {
        let asked = (m.role == MessageRole::Person).then(|| Request::new(&m.text))?;
        (!only_repeats(&asked)).then_some((at, asked))
    })?;
    earlier.truncate(at);
    Some(before)
}

/// "Check again, the name may be spelled in another way."
const CLOSER: &[&str] = &[
    "similar*",
    "cross check*",
    "crosscheck*",
    "double check*",
    "check again",
    "look again",
    "search again",
    "check once more",
    "check properly",
    "misspel*",
    "mis spel*",
    "sounds like",
    "spelling mistake*",
    "wrong spelling",
    "spelled wrong*",
    "spelled differently",
    "different spelling",
    "typo*",
    "எழுத்துப்பிழை",
    "எழுத்துப் பிழை",
    "மீண்டும் தேடு",
    "மீண்டும் பார்",
    "वर्तनी",
    "फिर से देख",
    "फिर से खोज",
    "मिलता जुलता",
];

/// The question before, when the person only wants it to be looked at more
/// closely. It and what came after are taken out of the conversation: having
/// said "I did not find it", a model says it again.
pub fn closer(r: &Request, earlier: &mut Vec<AssistantMessage>) -> Option<Request> {
    if !asks_closer(r) || earlier.last().is_none_or(|m| !m.changes.is_empty()) {
        return None;
    }
    let (at, before) = earlier.iter().enumerate().rev().find_map(|(at, m)| {
        let asked = (m.role == MessageRole::Person).then(|| Request::new(&m.text))?;
        (!only_repeats(&asked) && !asks_closer(&asked)).then_some((at, asked))
    })?;
    earlier.truncate(at);
    Some(before)
}

/// Whether the time named in the question before no longer counts.
pub fn wants_all(r: &Request) -> bool {
    r.has(kind::EVERY) || r.has(&["everything", "everywhere"])
}

fn asks_closer(r: &Request) -> bool {
    // "Fix the spelling mistakes" and "Is there a similar project?" are
    // requests of their own.
    let own = r.starts_with(kind::REWORD)
        || r.starts_with(kind::REMOVE)
        || r.has(&["fix", "correct"])
        || r.is_question() && r.starts_with(kind::ASKS)
        || [kind::SUMMARY, kind::NOTES, kind::FOLDER, kind::DRAFT]
            .iter()
            .any(|words| r.has(words));
    r.has(CLOSER) && !own
}

/// "Yes", "do it", "go ahead".
pub fn agrees(r: &Request) -> bool {
    const YES: &[&str] = &[
        "yes",
        "ok",
        "okay",
        "do",
        "it",
        "that",
        "them",
        "all",
        "go",
        "ahead",
        "apply",
        "please",
        "sure",
        "confirm",
        "now",
        "ஆம்",
        "சரி",
        "செய்",
        "हाँ",
        "हां",
        "ठीक",
        "है",
        "करो",
    ];
    let count = r.words().count();
    (1..=5).contains(&count)
        && r.words().all(|w| YES.contains(&w))
        && r.has(&[
            "yes",
            "do",
            "go ahead",
            "apply",
            "confirm",
            "sure",
            "ஆம்",
            "சரி",
            "செய்",
            "हाँ",
            "हां",
            "करो",
        ])
}

/// Whether the last answer proposed changes that nobody has decided on.
pub fn has_offer(earlier: &[AssistantMessage]) -> bool {
    earlier.last().is_some_and(|m| {
        let mut changes = m.changes.iter();
        changes.any(|c| c.state == ChangeState::Proposed)
    })
}
