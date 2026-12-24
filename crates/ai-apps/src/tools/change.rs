//! What an AI app may change, all of which a person can put right again.

use super::{check_folder, find, told, Told};
use crate::Desk;
use serde::{Deserialize, Deserializer};
use serde_json::json;

const DONE: &str = "Done.";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewFolder {
    name: String,
}

pub fn create_folder(desk: &dyn Desk, NewFolder { name }: NewFolder) -> Told {
    let folder = desk.create_folder(&name).map_err(told)?;
    Ok(json!({ "id": folder.id, "name": folder.name }).to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Move {
    meeting_id: String,
    /// Has to be there, so that forgetting it takes no meeting out of its
    /// folder.
    #[serde(deserialize_with = "given")]
    folder_id: Option<String>,
}

fn given<'de, D: Deserializer<'de>>(value: D) -> Result<Option<String>, D::Error> {
    Option::deserialize(value)
}

pub fn move_meeting(desk: &dyn Desk, to: Move) -> Told {
    find(desk, &to.meeting_id)?;
    if let Some(folder) = &to.folder_id {
        check_folder(desk, folder)?;
    }
    desk.move_meeting(&to.meeting_id, to.folder_id.as_deref())
        .map_err(told)?;
    Ok(DONE.into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rename {
    meeting_id: String,
    title: String,
}

pub fn rename_meeting(desk: &dyn Desk, Rename { meeting_id, title }: Rename) -> Told {
    find(desk, &meeting_id)?;
    if title.chars().any(char::is_control) {
        return Err("A title is one line of text.".into());
    }
    desk.rename_meeting(&meeting_id, &title).map_err(told)?;
    Ok(DONE.into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Note {
    meeting_id: String,
    text: String,
}

pub fn add_note(desk: &dyn Desk, Note { meeting_id, text }: Note) -> Told {
    find(desk, &meeting_id)?;
    desk.add_note(&meeting_id, &text).map_err(told)?;
    Ok(DONE.into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trash {
    meeting_id: String,
}

pub fn trash_meeting(desk: &dyn Desk, Trash { meeting_id }: Trash) -> Told {
    find(desk, &meeting_id)?;
    desk.trash_meeting(&meeting_id).map_err(told)?;
    Ok("Moved to the Trash. The user can put it back there.".into())
}
