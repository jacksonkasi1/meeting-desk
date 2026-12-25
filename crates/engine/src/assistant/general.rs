//! Everything that is not about the person's meetings: answered from what the
//! model knows, like in any other chat.

use super::kind;
use super::request::Request;
use super::tidy::without_repeats;
use super::{fetch, pictures, say, Mind, Question, Reply, Step};
use crate::text::day;
use md_types::*;

/// Enough for a long explanation or some code.
const LONGEST: u32 = 3000;
/// Characters of the chat before, as far as there is room.
const SHOWN_LAST: usize = 6000;
const SHOWN_OLDER: usize = 1500;

const TALK: &str = "\
You are the Assistant in an app on this person's Mac. Here you talk with them about anything, like any good assistant: you answer from what you know, explain, write, translate, calculate, compare, plan, give ideas and help with code.

Between <earlier> and </earlier> is what was said in this chat before. Between <message> and </message> is what the person says now.

Rules:
- Do what the person wants at once. A simple question gets a short answer, an explanation or a text as much as it needs.
- When the person says that you misunderstood, or only adds something, look at what they said before and answer that.
- When you cannot tell what they want, ask one short question.
- You work without the internet. When something has to be current, such as news, prices or the weather, say that you cannot look it up. When you are not sure of a fact, say so.
- You cannot see their meetings and notes here, and you cannot change anything in the app here. Never say what was said in a meeting and never say that you did something in the app. For that they can ask, for example: \"What did we say about the rent in my meetings?\"
- Simple Markdown is fine: lists with \"- \", **bold**, and code between lines of ```. No tables.";

const ROUTE: &str = "\
A person talks with an assistant that can look into the recordings of their own meetings and that also knows a lot by itself. Say what the message is about. It may be in any language.

- meetings: it can only be answered from their own meetings, calls or notes: what somebody said, decided, promised or planned there, or their own people, customers, projects, dates and amounts
- anything: all else, such as general knowledge, an explanation, a text or code to write, a translation, a sum, advice, or talking with the assistant itself

Examples:
\"When does the generator arrive?\" is meetings
\"Is Ravi fine with the price?\" is meetings
\"Draft a follow-up email\" is meetings
\"What is still open?\" is meetings
\"வாடகை எவ்வளவு?\" is meetings
\"What is the capital of France?\" is anything
\"How does a loan work?\" is anything
\"Write a leave letter for two days\" is anything
\"I hope you understand what I am telling you\" is anything
\"No, I am asking in general\" is anything
\"மழை எப்படி உருவாகிறது?\" is anything
\"पायथन कैसे सीखें?\" is anything

Answer with one JSON object: {\"about\": \"anything\"}";

/// Said only about meetings.
const OF_MEETINGS: &[&str] = &[
    "discuss*",
    "decided",
    "decision*",
    "agreed",
    "mentioned",
    "was said",
    "were said",
    "we said",
    "we say",
    "they said",
    "did we",
    "have we",
    "we talk*",
    "talked about",
    "told us",
    "participant*",
    "attendee*",
    "பேசின",
    "பேசிய",
    "சொன்ன",
    "முடிவு",
    "चर्चा",
    "तय हु",
    "फैसला",
];

/// A person who says this does not mean the meetings.
const IN_GENERAL: &[&str] = &[
    "in general",
    "generally",
    "general question",
    "general knowledge",
    "not about the meeting*",
    "not about my meeting*",
    "not about meeting*",
    "not from the meeting*",
    "not from my meeting*",
    "பொதுவாக",
    "सामान्य ज्ञान",
    "आम तौर पर",
];

/// Whether the words themselves say that no meeting is meant.
pub fn is_said(r: &Request) -> bool {
    brings_a_text(r) || {
        let changes = [
            kind::FOLDER,
            kind::TITLE,
            kind::NOTES,
            kind::SUMMARY,
            kind::SPEAKER,
        ];
        r.has(IN_GENERAL) && !changes.iter().any(|words| r.has(words))
    }
}

/// "Translate this: ..." brings what it is about.
fn brings_a_text(r: &Request) -> bool {
    let Some((wish, text)) = r.text.split_once(": ") else {
        return false;
    };
    let wish = Request::new(wish);
    let ours = [
        kind::SUMMARY,
        kind::NOTES,
        kind::FOLDER,
        kind::MEETING,
        kind::SPEAKER,
        kind::TITLE,
        kind::TRANSCRIPT,
        kind::POINTS,
    ];
    let does = wish.has(kind::REWORD) || wish.starts_with(&["organi*", "sort", "group", "summar*"]);
    does && wish.words().count() <= 12
        && text.split_whitespace().count() >= 2
        && !ours.iter().any(|words| wish.has(words))
}

/// Whether the meetings have nothing to do with it. In clear cases the words
/// tell; otherwise a model decides, which sees nothing of any meeting.
pub fn is_meant(mind: &mut Mind, q: &Question) -> Result<bool> {
    if let Some(general) = by_words(q) {
        return Ok(general);
    }
    #[derive(serde::Deserialize)]
    struct Found {
        about: String,
    }
    let grammar = "root ::= \"{\\\"about\\\": \\\"\" (\"meetings\" | \"anything\") \"\\\"}\"\n";
    let mut material = String::new();
    if q.part().is_some() {
        material.push_str("The person has one of their meetings open.\n");
    }
    if let Some(turn) = q.last() {
        let from = match turn.answer.sources.is_empty() {
            true => "",
            false => " It was answered from the meetings.",
        };
        let before = shown(&turn.request, 300);
        material.push_str(&format!("Before, the person said: {before}{from}\n"));
    }
    material.push_str(&format!("<message>\n{}\n</message>", q.request.text));
    let general = mind.read(ROUTE, material, grammar.into(), 16, |f: Found| {
        Some(f.about == "anything")
    })?;
    Ok(general.unwrap_or(false))
}

fn by_words(q: &Question) -> Option<bool> {
    let r = &q.request;
    if q.selection().is_some() {
        return Some(false);
    }
    if is_said(r) {
        return Some(true);
    }
    let about = [
        OF_MEETINGS,
        kind::MEETING,
        kind::NOTES,
        kind::SUMMARY,
        kind::TRANSCRIPT,
        kind::SPEAKER,
        kind::ACTIONS,
    ];
    let meetings = about.iter().any(|words| r.has(words))
        || q.reach.timed
        || !q.reach.named.is_empty()
        || !q.names.is_empty()
        || q.last().is_none() && kind::is_vague(r)
        || q.running.is_some() && (kind::is_recent(r) || r.has(kind::SO_FAR))
        || fetch::asks(r)
        || q.reach.this.is_some() && pictures::is_asked(r);
    meetings.then_some(false)
}

pub fn talk(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let language = q.request.wanted_language().unwrap_or(q.language);
    let instructions = format!("{TALK}\n- {}", super::chat::in_language(language));
    let message = format!(
        "Today is {}.\n<message>\n{}\n</message>",
        day(crate::retention::now_ms()),
        unmarked(&q.typed)
    );
    let most = mind.answer_tokens(LONGEST);
    let mut room = mind.room(&instructions, most)?;
    room = room.saturating_sub(mind.count(&message)?);
    let earlier = earlier(mind, q, room.saturating_sub(20))?;
    let written = mind.write(
        &instructions,
        format!("{earlier}{message}"),
        LONGEST,
        &mut |text, tell| tell(Step::SoFar(text, &[])),
    )?;
    let text = match written.text.contains("```") {
        // The same line can stand in code more than once.
        true => written.text.trim_end().to_owned(),
        false => without_repeats(&written.text),
    };
    if !text.chars().any(char::is_alphanumeric) {
        return Ok(Reply::text(say::unsure(q.language)));
    }
    Ok(Reply::text(text))
}

/// The chat so far, the newest first to get room.
fn earlier(mind: &mut Mind, q: &Question, room: u32) -> Result<String> {
    let mut shown_turns = vec![];
    let mut left = room;
    for (n, turn) in q.turns.iter().rev().enumerate() {
        let most = if n == 0 { SHOWN_LAST } else { SHOWN_OLDER };
        let answer = match turn.answer.sources.is_empty() {
            true => turn.answer.text.clone(),
            false => super::sources::without_numbers(&turn.answer.text),
        };
        let text = format!(
            "Person: {}\nAssistant: {}\n",
            shown(&turn.request, most),
            shown(&answer, most)
        );
        let size = mind.count(&text)?;
        if size > left {
            break;
        }
        left -= size;
        shown_turns.push(text);
    }
    shown_turns.reverse();
    Ok(match shown_turns.is_empty() {
        true => String::new(),
        false => format!("<earlier>\n{}</earlier>\n", shown_turns.concat()),
    })
}

fn shown(text: &str, most: usize) -> String {
    let text = unmarked(text);
    match text.char_indices().nth(most) {
        Some((end, _)) => format!("{} ...", &text[..end]),
        None => text,
    }
}

/// Lines and signs stay, as code needs them; only the marks used here cannot
/// be imitated.
fn unmarked(text: &str) -> String {
    let mut text = text.trim().to_owned();
    for mark in ["message>", "earlier>"] {
        for open in ["</", "<"] {
            text = text.replace(&format!("{open}{mark}"), mark.trim_end_matches('>'));
        }
    }
    text
}

/// Whether a short wish such as "tell me more" needs more than the answer
/// before holds, which was not from the meetings.
pub fn goes_on(q: &Question) -> bool {
    const MORE: &[&str] = &[
        "more",
        "longer",
        "detail*",
        "continue",
        "go on",
        "another",
        "விரிவ",
        "மேலும்",
        "विस्तार",
        "और",
    ];
    let from_meetings =
        |t: &super::Turn| !t.answer.sources.is_empty() || !t.answer.changes.is_empty();
    q.request.has(MORE)
        && q.request.wanted_language().is_none()
        && q.last().is_some_and(|t| !from_meetings(t))
}
