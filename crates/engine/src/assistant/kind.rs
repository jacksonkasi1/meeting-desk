//! What kind of request it is. Clear cases are decided by their words, in the
//! languages this application is made for; a model sees only the others, and
//! only the request itself. Nothing from a meeting has a say in this.

mod words;

pub use words::*;

use super::request::Request;
pub use super::running::is_recent;
use super::{fetch, general, pictures, Mind, Question, Turn};
use md_types::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Answer,
    /// Not about the meetings. Decided after the others, see `general.rs`.
    Talk,
    /// The person's own notes, as they are.
    Fetch,
    /// Changes the last answer in the conversation: "shorter, please".
    Rework,
    Summary,
    Notes,
    Library,
    Speakers,
    Transcript,
    Meeting,
    Open,
}

pub fn of(mind: &mut Mind, q: &Question) -> Result<Kind> {
    if let Some(kind) = by_words(q) {
        return Ok(kind);
    }
    // "Describe the picture" asks for no change.
    if pictures::is_asked(&q.request) && !may_change(&q.request) {
        return Ok(Kind::Answer);
    }
    let kind = by_model(mind, q)?;
    Ok(match kind {
        Kind::Meeting if speaks_of_removing(&q.request) => Kind::Answer,
        Kind::Transcript if speaks_of(&q.request, REWORD) => Kind::Answer,
        Kind::Library if wants_to_know(&q.request) => Kind::Answer,
        // The smallest model finds a task in anything.
        Kind::Answer | Kind::Rework | Kind::Open => kind,
        _ if !may_change(&q.request) => Kind::Answer,
        // There is nothing to put anything into.
        Kind::Summary | Kind::Notes | Kind::Speakers | Kind::Transcript
            if q.reach.target(&q.request).is_none() && q.request.is_question() =>
        {
            Kind::Answer
        }
        other => other,
    })
}

/// Whether the words can be a wish to change something. In Tamil and Hindi,
/// whose verbs take many forms, a whole sentence is given the benefit of the
/// doubt.
pub fn may_change(r: &Request) -> bool {
    let words = [
        CHANGE, ADD, REMOVE, REWORD, TITLE, FOLDER, SPEAKER, AGAIN, OWNS, TRANSCRIPT, SUMMARY,
        POINTS,
    ];
    words.iter().any(|w| r.has(w)) || r.language() != "English" && r.words().count() > 3
}

/// "What is this?", which can only be about what is going on.
pub fn is_vague(r: &Request) -> bool {
    let count = r.words().count();
    let asks = r.words().any(|w| VAGUE_ASKS.contains(&w));
    asks && count <= 7
        && r.words()
            .all(|w| VAGUE_ASKS.contains(&w) || VAGUE.contains(&w))
}

pub fn asks_to_summarise(r: &Request) -> bool {
    let again = r.has(SUMMARY) && r.has(AGAIN);
    let every = r.has(EVERY);
    let verb = r.starts_with(&["summar*"]) && !r.has(&["summary", "summaries"]);
    let write = r.has(SUMMARY)
        && r.has(&[
            "generate",
            "create",
            "write",
            "make",
            "உருவாக்க",
            "எழுத",
            "बनाओ",
            "बनाएं",
            "लिखो",
        ])
        && !r.has(REWORD)
        && !r.has(NOTES);
    again || write || verb && (every || r.has(AGAIN))
}

fn by_words(q: &Question) -> Option<Kind> {
    let r = &q.request;
    let edits = r.has(REWORD) || r.has(REMOVE);
    let selected = q.selection().is_some();
    if !selected && fetch::asks(r) {
        return Some(Kind::Fetch);
    }
    if !selected && general::is_said(r) {
        return Some(Kind::Answer);
    }
    if !selected && is_vague(r) {
        return Some(Kind::Answer);
    }
    if q.running.is_some() && !selected && !r.has(NOTES) && (is_recent(r) || r.has(SO_FAR)) {
        return Some(Kind::Answer);
    }
    if let Some(turn) = q.last().filter(|_| !selected && follows(r)) {
        return Some(follow_up(turn, r));
    }
    let asks = r.starts_with(ASKS);
    if asks && !(selected && edits) {
        return Some(Kind::Answer);
    }
    if r.has(NOTES) && r.has(ADD) && !r.has(SUMMARY) {
        return Some(match q.part() {
            // "Add a note under Key Points" is about the summary's own list.
            Some(MeetingPart::Notes) => Kind::Notes,
            _ if r.has(POINTS)
                && r.has(&["under", "in the key", "in key", "கீழ்", "के नीचे", "में"])
                && !r.has(&["my notes"]) =>
            {
                Kind::Summary
            }
            _ => Kind::Notes,
        });
    }
    if r.has(DRAFT) && !r.has(REMOVE) {
        return Some(Kind::Answer);
    }
    // "Go on" and "go through the steps" lead nowhere.
    let goes = r.first() != "go" || r.has(&["go to", "go back", "go into"]);
    if r.starts_with(OPEN) && goes
        || r.has(&["take me", "bring me"])
        || r.has(RECORD)
        || r.first() == "show" && r.has(PLACES)
    {
        return Some(Kind::Open);
    }
    if r.has(OPEN) && !r.language().eq("English") && !edits {
        return Some(Kind::Open);
    }
    if r.has(SPEAKER)
        && (edits
            || r.has(TITLE)
            || r.has(&["is", "merge", "name", "same", "என்பது", "இணை", "है", "मिला"]))
    {
        return Some(Kind::Speakers);
    }
    // "Give me the title of this meeting" wants to read it, not a new one.
    if (r.has(FOLDER) || r.has(TITLE)) && wants_to_know(r) {
        return Some(Kind::Answer);
    }
    if r.has(FOLDER) || r.starts_with(&["organi*", "sort", "group"]) {
        return Some(Kind::Library);
    }
    if r.has(&["transcribe"]) {
        return Some(Kind::Meeting);
    }
    if asks_to_summarise(r) {
        return Some(Kind::Meeting);
    }
    if r.has(TRANSCRIPT) && (edits && !r.has(REMOVE)) && !r.has(TRANSLATE) {
        let asks = speaks_of(r, REWORD);
        return Some(if asks { Kind::Answer } else { Kind::Transcript });
    }
    let owns = r.has(OWNS) && !asks;
    if r.has(SUMMARY) && (edits || r.has(ADD) || owns) || r.has(POINTS) && owns {
        return Some(Kind::Summary);
    }
    if r.has(POINTS) && (r.has(REMOVE) || r.starts_with(ADD)) && !r.has(NOTES) {
        let notes = q.part() == Some(MeetingPart::Notes);
        return Some(if notes { Kind::Notes } else { Kind::Summary });
    }
    if r.has(NOTES) && edits {
        return Some(Kind::Notes);
    }
    if selected {
        return Some(match q.part() {
            // What was said is never replaced by a translation.
            Some(MeetingPart::Transcript) if edits && !r.has(TRANSLATE) && !r.has(REMOVE) => {
                Kind::Transcript
            }
            Some(MeetingPart::Notes) if edits => Kind::Notes,
            Some(MeetingPart::Summary) if edits => Kind::Summary,
            _ => Kind::Answer,
        });
    }
    if r.has(TITLE) {
        return Some(Kind::Library);
    }
    if r.has(REMOVE) && r.has(MEETING) {
        let asks = speaks_of_removing(r);
        return Some(if asks { Kind::Answer } else { Kind::Meeting });
    }
    if r.starts_with(REWORD) && r.has(&["this", "it", "here", "இதை", "இது", "इसे", "इसको"])
    {
        match q.part() {
            Some(MeetingPart::Notes) => return Some(Kind::Notes),
            Some(MeetingPart::Summary) => return Some(Kind::Summary),
            _ => {}
        }
    }
    if r.has(&["summar*"]) || r.is_question() && !edits {
        return Some(Kind::Answer);
    }
    // "Last 3 days, what did we say about the rent": the question comes late.
    if r.has(LATER) && !may_change(r) {
        return Some(Kind::Answer);
    }
    None
}

/// A question word that does not come first.
const LATER: &[&str] = &[
    "what",
    "who",
    "when",
    "why",
    "how",
    "which",
    "mention*",
    "என்ன",
    "யார்",
    "क्या",
    "कौन",
];

/// "Somebody said to drop the Salem meeting, who?" asks about what was said
/// and deletes nothing. A wish begins with the word or asks the Assistant
/// for it: "Can you delete it?". Only in English, where the verb of a wish
/// comes first.
pub fn speaks_of_removing(r: &Request) -> bool {
    speaks_of(r, REMOVE) && r.first() != "get"
}

/// Whether a question only mentions what `verbs` do: "The transcript
/// mentions a fix, what was it?"
fn speaks_of(r: &Request, verbs: &[&str]) -> bool {
    let wish =
        r.starts_with(verbs) || r.has(&["please", "can you", "could you", "would you", "will you"]);
    let asks = r.is_question() || r.has(LATER);
    r.has(verbs) && asks && !wish && r.language() == "English"
}

/// A wish to be told something that is there already.
fn wants_to_know(r: &Request) -> bool {
    r.has(&[
        "give me the",
        "show me the",
        "remind me",
        "need to know",
        "want to know",
        "let me know",
    ]) && !r.has(REWORD)
}

/// Whether a short request only makes sense after the one before.
pub fn follows(r: &Request) -> bool {
    let count = r.words().count();
    let first = r.words().next().unwrap_or_default();
    let names_something = [
        SUMMARY, NOTES, FOLDER, SPEAKER, TITLE, TRANSCRIPT, MEETING, POINTS,
    ]
    .iter()
    .any(|w| r.has(w));
    if names_something || count > 9 {
        return false;
    }
    let begins = matches!(first, "and" | "also" | "now" | "but" | "instead")
        || r.has(&["மேலும்", "और", "अब"]);
    let changes = r.has(REWORD)
        || r.has(&[
            "short*",
            "long*",
            "brief*",
            "detail*",
            "more",
            "less",
            "bullet*",
            "சிறி",
            "விரிவ",
            "छोट",
            "विस्तार",
        ]);
    let language = r.wanted_language().is_some() && count <= 6;
    let points = r.has(&[
        "it",
        "that",
        "this",
        "them",
        "those",
        "இதை",
        "அதை",
        "இதனை",
        "इसे",
        "उसे",
        "इसको",
    ]);
    language || changes && (points || begins || count <= 4)
}

fn follow_up(turn: &Turn, r: &Request) -> Kind {
    match turn.answer.changes.first().map(|c| &c.what) {
        None if r.starts_with(ASKS) => Kind::Answer,
        None => Kind::Rework,
        Some(what) => of_change(what),
    }
}

pub fn of_change(what: &ProposedChange) -> Kind {
    use ProposedChange::*;
    match what {
        Summary { .. } => Kind::Summary,
        Notes { .. } => Kind::Notes,
        Library { .. } | CreateFolder { .. } | RenameFolder { .. } | DeleteFolder { .. } => {
            Kind::Library
        }
        Speaker { .. } | MergeSpeakers { .. } => Kind::Speakers,
        Passage { .. } => Kind::Transcript,
        Summarise { .. } | TranscribeAgain { .. } | DeleteMeeting { .. } => Kind::Meeting,
        Open { .. } => Kind::Open,
    }
}

const INSTRUCTIONS: &str = "\
You sort requests that people make in an app with their recorded meetings. Say what kind the request is. It may be in any language.

- answer: a question about what was said, or a wish for ideas, a list, a comparison, a draft or an explanation; also anything that has nothing to do with the app, such as a general question, a story, a sum or code
- summary: change the written summary of a meeting, its key points, decisions or action items
- notes: write in the person's own notes, or change them
- library: titles of meetings, or folders
- speakers: who a speaker is, or a speaker's name
- transcript: correct words in the transcript
- meeting: write a summary for meetings that have none, transcribe again, or delete a meeting
- open: go to a meeting, a folder, the settings or another place in the app

Examples:
\"Anything still open with the landlord\" is answer
\"Make a plan to learn Python in a month\" is answer
\"Leave out the part about lunch in the key points\" is summary
\"Ravi has to do the second action\" is summary
\"Remember for me that the keys are with Asha\" is notes
\"Tidy up my list, by customer\" is library
\"The first person is Meena\" is speakers
\"They said Karur, not Karoor\" is transcript
\"Get rid of this recording\" is meeting
\"Bring me to where they talk about rent\" is open
\"பட்ஜெட் பற்றி சொல்\" is answer
\"வாடிக்கையாளர் வாரியாக பிரி\" is library
\"मुझे किराए वाली बात सुननी है\" is open

When in doubt, it is answer. Answer with one JSON object: {\"kind\": \"answer\"}";

const KINDS: [(&str, Kind); 8] = [
    ("answer", Kind::Answer),
    ("summary", Kind::Summary),
    ("notes", Kind::Notes),
    ("library", Kind::Library),
    ("speakers", Kind::Speakers),
    ("transcript", Kind::Transcript),
    ("meeting", Kind::Meeting),
    ("open", Kind::Open),
];

#[derive(serde::Deserialize)]
struct Found {
    kind: String,
}

fn by_model(mind: &mut Mind, q: &Question) -> Result<Kind> {
    let names: Vec<_> = KINDS.iter().map(|(n, _)| format!("\"{n}\"")).collect();
    let grammar = format!(
        "root ::= \"{{\\\"kind\\\": \\\"\" kind \"\\\"}}\"\nkind ::= {}\n",
        names.join(" | ")
    );
    let looking = match q.part() {
        Some(MeetingPart::Summary) => "The person is looking at the summary of a meeting.\n",
        Some(MeetingPart::Transcript) => "The person is looking at the transcript of a meeting.\n",
        Some(MeetingPart::Notes) => "The person is writing notes about a meeting.\n",
        None => "",
    };
    let material = format!("{looking}<request>\n{}\n</request>", q.request.text);
    let kind = mind.read(INSTRUCTIONS, material, grammar, 16, |f: Found| {
        KINDS.iter().find(|(n, _)| *n == f.kind).map(|(_, k)| *k)
    })?;
    Ok(kind.unwrap_or(Kind::Answer))
}
