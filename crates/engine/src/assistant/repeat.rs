//! "Once again, do it", and "yes" to changes that wait for a click.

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
