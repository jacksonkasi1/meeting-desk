//! Conversations with the Assistant. See docs/assistant.md.

mod apply;
mod changes;
mod find;

pub use find::FoundPassage;

use crate::db::{json, to_json};
use crate::error::{invalid, not_found, state, R};
use crate::meetings::{self, clean_name, found};
use crate::store::now_ms;
use crate::{folders, trash, Store};
use md_types::{
    AssistantAsk, AssistantFocus, AssistantMessage, AssistantScope, AssistantSource, ChangeState,
    Conversation, ConversationInfo, MessageRole, MessageState, ProposedChange, Result, UsedModel,
};
use rusqlite::types::ValueRef;
use rusqlite::{Connection, OptionalExtension, Row};
use uuid::Uuid;

/// Characters in a question, and in what was selected for it.
const MAX_QUESTION: usize = 20_000;
const MAX_SELECTION: usize = 200_000;
/// Characters of the first question that become the title.
const TITLE: usize = 60;
const MAX_MESSAGES: usize = 2000;
const MAX_SCOPE: usize = 5000;

const UNFINISHED: &str = "state IN ('waiting', 'reading', 'writing')";

/// An answer once nothing more is written to it.
#[derive(Debug, Clone, PartialEq)]
pub struct FinishedAnswer {
    pub text: String,
    /// `Done`, `Stopped` or `Failed`.
    pub state: MessageState,
    pub sources: Vec<AssistantSource>,
    pub changes: Vec<ProposedChange>,
    pub model: Option<UsedModel>,
    /// Ids of all meetings whose words the model was given, named or not.
    pub read: Vec<String>,
}

fn state_name(state: &MessageState) -> &'static str {
    match state {
        MessageState::Done => "done",
        MessageState::Waiting => "waiting",
        MessageState::Reading => "reading",
        MessageState::Writing => "writing",
        MessageState::Stopped => "stopped",
        MessageState::Failed { .. } => "failed",
    }
}

fn error_of(state: &MessageState) -> R<Option<String>> {
    match state {
        MessageState::Failed { error } => Ok(Some(to_json(error)?)),
        _ => Ok(None),
    }
}

fn optional<T: serde::de::DeserializeOwned>(r: &Row, column: usize) -> rusqlite::Result<Option<T>> {
    match r.get_ref(column)? {
        ValueRef::Null => Ok(None),
        _ => json(r, column).map(Some),
    }
}

fn message(r: &Row) -> rusqlite::Result<AssistantMessage> {
    let state = match r.get_ref(4)?.as_str()? {
        "waiting" => MessageState::Waiting,
        "reading" => MessageState::Reading,
        "writing" => MessageState::Writing,
        "stopped" => MessageState::Stopped,
        "failed" => MessageState::Failed { error: json(r, 5)? },
        _ => MessageState::Done,
    };
    Ok(AssistantMessage {
        id: r.get(0)?,
        role: match r.get_ref(1)?.as_str()? {
            "person" => MessageRole::Person,
            _ => MessageRole::Assistant,
        },
        at_ms: r.get(2)?,
        text: r.get(3)?,
        state,
        sources: json(r, 6)?,
        changes: vec![],
        selection: optional::<AssistantFocus>(r, 7)?.and_then(|f| f.selection),
        model: optional(r, 8)?,
    })
}

fn info(r: &Row) -> rusqlite::Result<ConversationInfo> {
    Ok(ConversationInfo {
        id: r.get(0)?,
        title: r.get(1)?,
        scope: json(r, 2)?,
        updated_at_ms: r.get(3)?,
    })
}

/// Whether a message is about a meeting in the Trash. Until that is restored
/// it is shown as `meeting_forgotten` would leave it (008_assistant.sql).
const TRASHED: &str = "EXISTS (SELECT 1 FROM meetings t WHERE t.trashed_at_ms IS NOT NULL AND (
    instr(messages.sources, '\"' || t.id || '\"') > 0
    OR instr(messages.about, '\"' || t.id || '\"') > 0
    OR EXISTS (SELECT 1 FROM message_changes c WHERE c.message_id = messages.id
               AND (instr(c.what, '\"' || t.id || '\"') > 0
                    OR instr(coalesce(c.undo, ''), '\"' || t.id || '\"') > 0))))";

const INFO: &str = "SELECT id, title, scope, updated_at_ms FROM conversations";

fn load(db: &Connection, id: &str) -> R<Conversation> {
    let info = db.query_row(&format!("{INFO} WHERE id = ?1"), [id], info)?;
    let mut messages = db
        .prepare_cached(&format!(
            "SELECT id, role, at_ms, text, state, error, sources, focus, model, {TRASHED}
             FROM messages WHERE conversation_id = ?1 ORDER BY position"
        ))?
        .query_map([id], |r| Ok((message(r)?, r.get::<_, bool>(9)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (message, trashed) in &mut messages {
        if message.role == MessageRole::Person {
            message.selection.take_if(|_| *trashed);
        } else if *trashed {
            message.text.clear();
            message.sources.clear();
        } else {
            message.changes = changes::of(db, &message.id)?;
        }
    }
    let messages = messages.into_iter().map(|(message, _)| message).collect();
    Ok(Conversation { info, messages })
}

/// The first line of a question, cut between words.
fn title_of(question: &str) -> String {
    let line = question.trim().lines().next().unwrap_or_default();
    let mut title = String::new();
    let mut length = 0;
    for word in line.split_whitespace() {
        let more = word.chars().count() + usize::from(length > 0);
        if length + more > TITLE {
            if title.is_empty() {
                title.extend(word.chars().take(TITLE));
            }
            title.push('…');
            break;
        }
        if length > 0 {
            title.push(' ');
        }
        title.push_str(word);
        length += more;
    }
    title.retain(|c| !c.is_control());
    title
}

fn check_ask(db: &Connection, ask: &AssistantAsk) -> R<()> {
    if ask.text.trim().is_empty() {
        return Err(invalid("Write a question first.").into());
    }
    if ask.text.chars().count() > MAX_QUESTION {
        return Err(invalid("This question is too long.").into());
    }
    if let Some(focus) = &ask.focus {
        meetings::load(db, &focus.meeting_id)?;
        let selected = focus.selection.as_ref();
        if selected.is_some_and(|s| s.text.chars().count() > MAX_SELECTION) {
            return Err(invalid("Too much is selected. Select less and ask again.").into());
        }
    }
    match &ask.scope {
        AssistantScope::Folder { id } if !folders::exists(db, id)? => Err(not_found().into()),
        AssistantScope::Meetings { ids } if ids.len() > MAX_SCOPE => {
            Err(invalid("Too many meetings are chosen.").into())
        }
        _ => Ok(()),
    }
}

fn check_idle(db: &Connection, conversation: &str) -> R<()> {
    let sql = format!(
        "SELECT EXISTS (SELECT 1 FROM messages WHERE conversation_id = ?1 AND {UNFINISHED})"
    );
    if db.query_row(&sql, [conversation], |r| r.get(0))? {
        return Err(state("Wait for the answer, or stop it first.").into());
    }
    Ok(())
}

fn touch(db: &Connection, conversation: &str) -> R<()> {
    db.execute(
        "UPDATE conversations SET updated_at_ms = ?2 WHERE id = ?1",
        (conversation, now_ms()),
    )?;
    Ok(())
}

/// The meeting in view, and the only one asked about: an answer holds
/// something of them even when it names no source.
fn about(ask: &AssistantAsk) -> Vec<&str> {
    let mut ids: Vec<&str> = ask.focus.iter().map(|f| f.meeting_id.as_str()).collect();
    if let AssistantScope::Meetings { ids: chosen } = &ask.scope {
        if let [only] = chosen.as_slice() {
            if !ids.contains(&only.as_str()) {
                ids.push(only);
            }
        }
    }
    ids
}

/// The meetings a finished answer names or was made from.
fn named(answer: &FinishedAnswer) -> Vec<&str> {
    let mut ids: Vec<&str> = answer
        .sources
        .iter()
        .map(|s| s.meeting_id.as_str())
        .collect();
    ids.extend(answer.changes.iter().flat_map(changes::meetings));
    ids.extend(answer.read.iter().map(String::as_str));
    ids
}

impl Store {
    /// Newest first.
    pub fn conversations(&self) -> Result<Vec<ConversationInfo>> {
        self.0.read(|db| {
            let sql = format!("{INFO} ORDER BY updated_at_ms DESC, rowid DESC");
            let mut statement = db.prepare_cached(&sql)?;
            let rows = statement.query_map([], info)?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })
    }

    pub fn conversation(&self, id: &str) -> Result<Conversation> {
        self.0.read(|db| {
            // One snapshot, so an answer cannot end between the queries.
            let db = db.unchecked_transaction()?;
            load(&db, id)
        })
    }

    /// Saves a question and an empty answer that waits. Returns the id of the
    /// answer with the conversation.
    pub fn ask_question(&self, ask: &AssistantAsk) -> Result<(Conversation, String)> {
        let answer = Uuid::new_v4().to_string();
        let conversation = self.0.write(|tx| {
            check_ask(tx, ask)?;
            let now = now_ms();
            let scope = to_json(&ask.scope)?;
            let id = match &ask.conversation_id {
                Some(id) => {
                    let sql =
                        "UPDATE conversations SET scope = ?2, updated_at_ms = ?3 WHERE id = ?1";
                    found(tx.execute(sql, (id, &scope, now))?)?;
                    check_idle(tx, id)?;
                    id.clone()
                }
                None => {
                    let id = Uuid::new_v4().to_string();
                    tx.execute(
                        "INSERT INTO conversations VALUES (?1, ?2, ?3, ?4)",
                        (&id, title_of(&ask.text), &scope, now),
                    )?;
                    id
                }
            };
            let count: usize = tx.query_row(
                "SELECT coalesce(max(position) + 1, 0) FROM messages WHERE conversation_id = ?1",
                [&id],
                |r| r.get(0),
            )?;
            if count >= MAX_MESSAGES {
                return Err(invalid("This conversation is full. Start a new one.").into());
            }
            let focus = ask.focus.as_ref();
            tx.execute(
                "INSERT INTO messages (id, conversation_id, position, role, at_ms, text, state,
                     scope, focus, about)
                 VALUES (?1, ?2, ?3, 'person', ?4, ?5, 'done', ?6, ?7, ?8)",
                (
                    Uuid::new_v4().to_string(),
                    &id,
                    count,
                    now,
                    ask.text.trim(),
                    &scope,
                    focus.map(to_json).transpose()?,
                    to_json(&focus.iter().map(|f| &f.meeting_id).collect::<Vec<_>>())?,
                ),
            )?;
            tx.execute(
                "INSERT INTO messages (id, conversation_id, position, role, at_ms, text, state, about)
                 VALUES (?1, ?2, ?3, 'assistant', ?4, '', 'waiting', ?5)",
                (&answer, &id, count + 1, now, to_json(&about(ask))?),
            )?;
            load(tx, &id)
        })?;
        Ok((conversation, answer))
    }

    /// What an answer is to. Without a focus once its meeting is deleted.
    pub fn question_of(&self, answer_id: &str) -> Result<AssistantAsk> {
        self.0.read(|db| question_of(db, answer_id))
    }

    /// Empties an answer, so that it is written again. Not while it is being
    /// written, and not when its changes were made.
    pub fn reset_answer(&self, answer_id: &str) -> Result<Conversation> {
        self.0.write(|tx| {
            let (conversation, now): (String, String) = tx.query_row(
                "SELECT conversation_id, state FROM messages
                 WHERE id = ?1 AND role = 'assistant'",
                [answer_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            if !matches!(now.as_str(), "stopped" | "failed" | "done") {
                return Err(state("This question is being answered.").into());
            }
            check_idle(tx, &conversation)?;
            if changes::any(tx, answer_id, ChangeState::Applied)? {
                return Err(state("Undo the changes of this answer first.").into());
            }
            tx.execute(
                "DELETE FROM message_changes WHERE message_id = ?1",
                [answer_id],
            )?;
            tx.execute(
                "UPDATE messages SET state = 'waiting', error = NULL, text = '', sources = '[]',
                     model = NULL, at_ms = ?2, about = ?3 WHERE id = ?1",
                (
                    answer_id,
                    now_ms(),
                    to_json(&about(&question_of(tx, answer_id)?))?,
                ),
            )?;
            touch(tx, &conversation)?;
            load(tx, &conversation)
        })
    }

    /// Returns false when nobody wants the answer any more: it was stopped or
    /// deleted, or is finished.
    pub fn set_answer_state(&self, answer_id: &str, state: &MessageState) -> Result<bool> {
        self.0.write(|tx| {
            let sql = format!(
                "UPDATE messages SET state = ?2, error = ?3 WHERE id = ?1 AND {UNFINISHED}"
            );
            let rows = tx.execute(&sql, (answer_id, state_name(state), error_of(state)?))?;
            Ok(rows > 0)
        })
    }

    /// Saves an answer, unless nobody wants it any more. One about a meeting
    /// that was deleted while it was written is saved as stopped and empty.
    pub fn finish_answer(&self, answer_id: &str, answer: FinishedAnswer) -> Result<bool> {
        self.0.write(|tx| {
            let mut exists = tx
                .prepare_cached("SELECT 1 FROM meetings WHERE id = ?1 AND trashed_at_ms IS NULL")?;
            let mut gone = false;
            for id in named(&answer) {
                gone |= !exists.exists([id])?;
            }
            let answer = if gone {
                FinishedAnswer {
                    text: String::new(),
                    state: MessageState::Stopped,
                    sources: vec![],
                    changes: vec![],
                    model: answer.model,
                    read: vec![],
                }
            } else {
                answer
            };
            remember(tx, answer_id, named(&answer))?;
            let sql = format!(
                "UPDATE messages SET state = ?2, error = ?3, text = ?4, sources = ?5, model = ?6,
                     at_ms = ?7
                 WHERE id = ?1 AND {UNFINISHED} RETURNING conversation_id"
            );
            let conversation: Option<String> = tx
                .query_row(
                    &sql,
                    (
                        answer_id,
                        state_name(&answer.state),
                        error_of(&answer.state)?,
                        &answer.text,
                        to_json(&answer.sources)?,
                        answer.model.as_ref().map(to_json).transpose()?,
                        now_ms(),
                    ),
                    |r| r.get(0),
                )
                .optional()?;
            let Some(conversation) = conversation else {
                return Ok(false);
            };
            changes::add(tx, answer_id, &answer.changes)?;
            touch(tx, &conversation)?;
            Ok(true)
        })
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<()> {
        let title = clean_name(title)?;
        let sql = "UPDATE conversations SET title = ?2 WHERE id = ?1";
        self.0.write(|tx| found(tx.execute(sql, (id, title))?))
    }

    /// Changes it made to meetings stay.
    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        let sql = "DELETE FROM conversations WHERE id = ?1";
        self.0.write(|tx| found(tx.execute(sql, [id])?))?;
        self.0.truncate_wal()
    }

    /// Only for when the store opens: nothing writes them any more.
    pub(crate) fn stop_unfinished_answers(&self) -> Result<()> {
        let sql = format!("UPDATE messages SET state = 'stopped' WHERE {UNFINISHED}");
        self.0.write(|tx| Ok(tx.execute(&sql, []).map(|_| ())?))
    }
}

/// Notes which meetings an answer is about, for when one of them is deleted.
/// It was written with the answers before it in mind, so theirs count too.
fn remember(tx: &Connection, answer_id: &str, ids: Vec<&str>) -> R<()> {
    let mut statement = tx.prepare_cached(
        "SELECT m.about FROM messages a JOIN messages m ON m.conversation_id = a.conversation_id
              AND m.position IN (a.position, a.position - 2)
         WHERE a.id = ?1",
    )?;
    let before = statement.query_map([answer_id], |r| json::<Vec<String>>(r, 0))?;
    let mut all: Vec<String> = ids.into_iter().map(str::to_owned).collect();
    for about in before {
        all.extend(about?);
    }
    all.sort();
    all.dedup();
    let sql = format!("UPDATE messages SET about = ?2 WHERE id = ?1 AND {UNFINISHED}");
    tx.execute(&sql, (answer_id, to_json(&all)?))?;
    Ok(())
}

fn question_of(db: &Connection, answer_id: &str) -> R<AssistantAsk> {
    let mut ask = db.query_row(
        "SELECT q.conversation_id, q.text, q.scope, q.focus
         FROM messages a JOIN messages q ON q.conversation_id = a.conversation_id
              AND q.position = a.position - 1 AND q.role = 'person'
         WHERE a.id = ?1 AND a.role = 'assistant'",
        [answer_id],
        |r| {
            Ok(AssistantAsk {
                conversation_id: r.get(0)?,
                text: r.get(1)?,
                scope: json(r, 2)?,
                focus: optional(r, 3)?,
            })
        },
    )?;
    let trashed = match &ask.focus {
        Some(focus) => trash::holds(db, &focus.meeting_id)?,
        None => false,
    };
    ask.focus.take_if(|_| trashed);
    Ok(ask)
}
