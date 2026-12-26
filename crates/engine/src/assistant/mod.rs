//! Answers a question and proposes changes. See docs/assistant.md.
//!
//! The smallest model on offer has to manage this, so it is asked one small
//! thing at a time, its answer has a fixed form wherever that is possible, and
//! what it says is checked against what there is. Nothing here changes
//! anything.

mod alike;
mod chat;
mod each;
mod faithful;
mod fetch;
mod general;
pub(crate) mod instruct;
mod kind;
mod language;
mod library;
mod material;
mod meeting;
mod mind;
mod notes;
mod passages;
mod people;
mod pictures;
mod places;
mod ranking;
mod repeat;
mod repeats;
mod request;
mod restyle;
pub(crate) mod revise;
mod rework;
mod rewrite;
mod running;
mod say;
mod scope;
mod small_talk;
mod sources;
pub(crate) mod spoken;
mod summary;
mod swap;
mod tidy;
mod translate;

#[cfg(test)]
mod tests;

pub(crate) use mind::{stoppable, Mind, Near, Step};
pub(crate) use running::LiveWords;

use self::kind::Kind;
use self::request::Request;
use self::scope::Reach;
use md_store::LibraryEntry;
use md_types::*;

/// Questions and answers of the conversation a model hears about. More would
/// only confuse a small one.
const TURNS: usize = 4;

/// A question, and what was said before it, oldest first.
pub(crate) struct Asked {
    pub ask: AssistantAsk,
    pub earlier: Vec<AssistantMessage>,
}

#[derive(Debug, Default)]
pub(crate) struct Reply {
    pub text: String,
    pub sources: Vec<AssistantSource>,
    pub changes: Vec<ProposedChange>,
}

impl Reply {
    fn text(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            ..Self::default()
        }
    }

    fn change(text: impl Into<String>, change: ProposedChange) -> Self {
        Self::changes(text, vec![change])
    }

    fn changes(text: impl Into<String>, changes: Vec<ProposedChange>) -> Self {
        Self {
            text: text.into(),
            changes,
            ..Self::default()
        }
    }
}

/// One question and one answer from earlier in the conversation.
struct Turn {
    request: String,
    answer: AssistantMessage,
}

fn turns(earlier: Vec<AssistantMessage>) -> Vec<Turn> {
    let mut turns = vec![];
    let mut request = None;
    for message in earlier {
        match message.role {
            MessageRole::Person => request = Some(message.text),
            // One that failed says nothing about what "it" is.
            MessageRole::Assistant if message.text.is_empty() => request = None,
            MessageRole::Assistant => {
                if let Some(request) = request.take() {
                    turns.push(Turn {
                        request,
                        answer: message,
                    });
                }
            }
        }
    }
    let old = turns.len().saturating_sub(TURNS);
    turns.split_off(old)
}

/// Everything known about a question before a model is asked.
struct Question {
    request: Request,
    /// As typed, with its lines.
    typed: String,
    turns: Vec<Turn>,
    focus: Option<AssistantFocus>,
    reach: Reach,
    /// The meeting being recorded now.
    running: Option<LibraryEntry>,
    /// What a person reads: names of languages in English, for the model.
    language: &'static str,
    /// Names the meetings spell in another way.
    names: Vec<alike::Alike>,
    /// What the person said when the question before was to be looked at more
    /// closely. `request` is then that question.
    closer: Option<Request>,
}

impl Question {
    fn selection(&self) -> Option<&AssistantSelection> {
        let selection = self.focus.as_ref()?.selection.as_ref();
        selection.filter(|s| !s.text.trim().is_empty())
    }

    fn part(&self) -> Option<MeetingPart> {
        self.focus.as_ref().map(|f| f.part)
    }

    /// Whether something should happen to the meeting being recorded.
    fn targets_running(&self) -> bool {
        let target = self.reach.target(&self.request);
        let running = self.running.as_ref();
        running.is_some_and(|r| target.is_some_and(|t| t.meeting_id == r.meeting_id))
    }

    fn last(&self) -> Option<&Turn> {
        self.turns.last()
    }
}

/// Fails only when nothing can be asked: cancelled, or trouble with the model
/// or the disk. A request it cannot deal with gets an answer that says so.
pub(crate) fn answer(mind: &mut Mind, mut asked: Asked) -> Result<Reply> {
    let mut request = Request::new(&asked.ask.text);
    let mut typed = std::mem::take(&mut asked.ask.text);
    if repeat::agrees(&request) && repeat::has_offer(&asked.earlier) {
        return Ok(Reply::text(say::press_apply(request.language())));
    }
    // "Once again" is the request before, and not a question about meetings.
    if let Some(before) = repeat::meant(&request, &mut asked.earlier) {
        typed.clone_from(&before.text);
        request = before;
    }
    let closer = repeat::closer(&request, &mut asked.earlier).map(|before| {
        typed.clone_from(&before.text);
        std::mem::replace(&mut request, before)
    });
    let live = mind.live.filter(|l| l.running);
    if let Some(kind) = small_talk::of(&request) {
        let text = say::small_talk(request.language(), kind, live.is_some());
        return Ok(Reply::text(text));
    }
    let turns = turns(asked.earlier);
    let running = live.map(|l| l.words.meeting_id.as_str());
    let ever = closer.as_ref().is_some_and(repeat::wants_all);
    let reach = Reach::new(mind.store, &asked.ask, &request, running, ever)?;
    let running = match running {
        Some(id) => scope::one(mind.store, id)?,
        None => None,
    };
    let language = request.language();
    let mut question = Question {
        language,
        request,
        typed,
        turns,
        focus: asked.ask.focus,
        reach,
        running,
        names: vec![],
        closer,
    };
    question.names = names(mind, &question)?;
    let mut kind = kind::of(mind, &question)?;
    if kind == Kind::Rework && general::goes_on(&question) {
        kind = Kind::Answer;
    }
    if kind == Kind::Answer && general::is_meant(mind, &question)? {
        kind = Kind::Talk;
    }
    if question.targets_running() {
        kind = match kind {
            // The summary comes after the recording, but the words are here.
            Kind::Meeting if kind::asks_to_summarise(&question.request) => {
                if question.request.has(kind::EVERY) {
                    Kind::Meeting
                } else {
                    Kind::Answer
                }
            }
            Kind::Summary | Kind::Speakers | Kind::Transcript | Kind::Meeting => {
                return Ok(Reply::text(say::still_recording(language)));
            }
            other => other,
        };
    }
    // Only these read a meeting without gathering material.
    if matches!(
        kind,
        Kind::Summary | Kind::Notes | Kind::Speakers | Kind::Transcript
    ) {
        let target = question.reach.target(&question.request);
        mind.reads(target.map(|t| t.meeting_id.as_str()));
    }
    let selected = question.selection().and(question.focus.as_ref());
    mind.reads(selected.map(|f| f.meeting_id.as_str()));
    let reply = match kind {
        Kind::Answer => chat::answer(mind, &question),
        Kind::Talk => general::talk(mind, &question),
        Kind::Fetch => fetch::fetch(mind, &question),
        Kind::Rework => rework::rework(mind, &question),
        Kind::Summary => summary::change(mind, &question),
        Kind::Notes => notes::write(mind, &question),
        Kind::Library => library::organise(mind, &question),
        Kind::Speakers => people::name(mind, &question),
        Kind::Transcript => passages::correct(mind, &question),
        Kind::Meeting => meeting::act(mind, &question),
        Kind::Open => places::open(mind, &question),
    };
    match reply {
        // A worker says this of a text beyond its context.
        Err(e) if e.code == ErrorCode::InvalidInput => Ok(Reply::text(say::too_long(language))),
        other => other,
    }
}

/// Names of the request, and of the one before that it may go on about.
fn names(mind: &Mind, q: &Question) -> Result<Vec<alike::Alike>> {
    if q.selection().is_some() {
        return Ok(vec![]);
    }
    let entries = q.reach.to_read(&q.request).iter();
    let ids: Vec<String> = entries.map(|e| e.meeting_id.clone()).collect();
    let mut texts = vec![q.request.text.as_str()];
    texts.extend(q.closer.as_ref().map(|r| r.text.as_str()));
    texts.extend(q.last().map(|t| t.request.as_str()));
    alike::find(mind.store, &ids, &texts, q.closer.is_some())
}

fn reference(entry: &LibraryEntry) -> MeetingRef {
    MeetingRef {
        meeting_id: entry.meeting_id.clone(),
        title: entry.title.clone(),
    }
}
