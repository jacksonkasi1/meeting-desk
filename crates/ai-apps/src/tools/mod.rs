//! What an AI app can ask for. Every answer has a size limit, and every
//! argument is checked: whoever sends it is a program we do not know.

mod change;
mod describe;
mod read;

pub(crate) use describe::list;

use crate::Desk;
use md_types::{AiAppsAccess, AppError, ErrorCode, Meeting};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

const MAX_ID: usize = 64;
/// Characters of meetings in one answer.
const MAX_TEXT: usize = 60_000;
const READ: [&str; 9] = [
    "list_folders",
    "list_meetings",
    "get_meeting",
    "get_transcript",
    "live_transcript",
    "search",
    "list_people",
    "export_meeting",
    "list_trash",
];
const CHANGE: [&str; 5] = [
    "create_folder",
    "move_meeting",
    "rename_meeting",
    "add_note",
    "trash_meeting",
];
const NO_READING: &str = "The user has switched off access to meetings in Meeting Desk.";
const NO_CHANGES: &str = "AI apps may not make changes. The user can allow it in the settings of \
    Meeting Desk, with \"Let AI apps make changes\".";

pub(crate) fn exists(tool: &str) -> bool {
    READ.contains(&tool) || CHANGE.contains(&tool)
}

/// The text for the model, or why there is none.
type Told = Result<String, String>;

pub(crate) fn run(desk: &dyn Desk, access: AiAppsAccess, tool: &str, arguments: Value) -> Told {
    if !access.read {
        return Err(NO_READING.into());
    }
    if CHANGE.contains(&tool) && !access.change {
        return Err(NO_CHANGES.into());
    }
    match tool {
        "list_folders" => read::folders(desk, take(arguments)?),
        "list_meetings" => read::meetings(desk, take(arguments)?),
        "get_meeting" => read::meeting(desk, take(arguments)?),
        "get_transcript" => read::transcript(desk, take(arguments)?),
        "live_transcript" => {
            take::<Nothing>(arguments)?;
            read::live(desk)
        }
        "search" => read::search(desk, take(arguments)?),
        "list_people" => read::people(desk, take(arguments)?),
        "export_meeting" => read::export(desk, take(arguments)?),
        "list_trash" => read::trash(desk, take(arguments)?),
        "create_folder" => change::create_folder(desk, take(arguments)?),
        "move_meeting" => change::move_meeting(desk, take(arguments)?),
        "rename_meeting" => change::rename_meeting(desk, take(arguments)?),
        "add_note" => change::add_note(desk, take(arguments)?),
        "trash_meeting" => change::trash_meeting(desk, take(arguments)?),
        _ => Err("There is no tool with this name.".into()),
    }
}

/// What is wrong is told only to whoever sent it, and never logged.
fn take<T: DeserializeOwned>(arguments: Value) -> Result<T, String> {
    serde_json::from_value(arguments).map_err(|e| {
        let why: String = e.to_string().chars().take(200).collect();
        format!("The arguments do not fit this tool: {why}")
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Nothing {}

/// Which part of a longer list.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Part {
    #[serde(default)]
    offset: usize,
    limit: Option<usize>,
}

fn told(error: AppError) -> String {
    match error.action {
        Some(action) => format!("{} {action}", error.message),
        None => error.message,
    }
}

fn check_id(id: &str) -> Result<(), String> {
    let fits = !id.is_empty()
        && id.len() <= MAX_ID
        && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    fits.then_some(())
        .ok_or_else(|| "This is not an id from Meeting Desk.".to_owned())
}

/// A meeting that is there and not in the Trash. Everything about one meeting
/// goes through here.
fn find(desk: &dyn Desk, id: &str) -> Result<Meeting, String> {
    check_id(id)?;
    let store = desk.store();
    // The store counts one in the Trash as gone.
    store.meeting(id).map_err(|e| match e.code {
        ErrorCode::NotFound => "There is no meeting with this id.".to_owned(),
        _ => told(e),
    })
}

/// Fails when there is no such folder.
fn check_folder(desk: &dyn Desk, id: &str) -> Result<(), String> {
    check_id(id)?;
    let folders = desk.store().folders().map_err(told)?;
    match folders.iter().any(|f| f.id == id) {
        true => Ok(()),
        false => Err("There is no folder with this id.".into()),
    }
}

/// One part of a list, how long all of it is, and where the next part starts.
fn part<T: Serialize>(
    name: &str,
    all: Vec<impl Into<T>>,
    offset: usize,
    limit: Option<usize>,
    (usual, most): (usize, usize),
) -> String {
    let total = all.len();
    let limit = limit.unwrap_or(usual).clamp(1, most);
    let shown: Vec<T> = all
        .into_iter()
        .skip(offset)
        .take(limit)
        .map(Into::into)
        .collect();
    let end = offset.saturating_add(shown.len());
    let mut out = json!({ name: shown, "total": total });
    if end < total && offset < total {
        out["next_offset"] = end.into();
    }
    out.to_string()
}

/// The beginning of a text, and whether that is all of it.
fn cut(text: &str, most: usize) -> (&str, bool) {
    match text.char_indices().nth(most) {
        Some((end, _)) => (&text[..end], false),
        None => (text, true),
    }
}
