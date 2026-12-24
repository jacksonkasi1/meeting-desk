//! Quick notes. Files and pictures go the same way as those of a meeting's
//! notes.

use super::{blocking, notes};
use crate::state::App;
use md_store::Store;
use md_types::*;
use serde_json::Value;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};

async fn read<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Store) -> Result<T> + Send + 'static,
) -> Result<T> {
    blocking(move || f(&app.state::<App>().engine.store)).await
}

/// Tells every window that notes are different now.
async fn change<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Store) -> Result<T> + Send + 'static,
) -> Result<T> {
    blocking(move || {
        let done = f(&app.state::<App>().engine.store)?;
        let _ = app.emit("quick-notes-changed", ());
        Ok(done)
    })
    .await
}

#[tauri::command]
pub async fn quick_notes(app: AppHandle, query: Option<String>) -> Result<Vec<QuickNoteInfo>> {
    read(app, move |s| s.quick_notes(query.as_deref())).await
}

#[tauri::command]
pub async fn quick_notes_of(app: AppHandle, meeting_id: String) -> Result<Vec<QuickNoteInfo>> {
    read(app, move |s| s.quick_notes_of(&meeting_id)).await
}

#[tauri::command]
pub async fn quick_note(app: AppHandle, id: String) -> Result<QuickNote> {
    read(app, move |s| s.quick_note(&id)).await
}

#[tauri::command]
pub async fn new_quick_note(app: AppHandle) -> Result<String> {
    change(app, |s| s.new_quick_note()).await
}

/// `base` is the revision that was on the screen. `keep` puts the state before
/// into the history, as before a transform.
#[tauri::command]
pub async fn save_quick_note(
    app: AppHandle,
    id: String,
    doc: Value,
    base: u32,
    keep: Option<bool>,
) -> Result<QuickNoteSaved> {
    let keep = keep.unwrap_or(false);
    change(app, move |s| s.save_quick_note(&id, &doc, base, keep)).await
}

#[tauri::command]
pub async fn delete_quick_note(app: AppHandle, id: String) -> Result<()> {
    change(app, move |s| s.delete_quick_note(&id)).await
}

#[tauri::command]
pub async fn restore_quick_note(app: AppHandle, id: String) -> Result<()> {
    change(app, move |s| s.restore_quick_note(&id)).await
}

/// Without a meeting, the note is taken away from the one it was added to.
#[tauri::command]
pub async fn attach_quick_note(
    app: AppHandle,
    id: String,
    meeting_id: Option<String>,
) -> Result<()> {
    change(app, move |s| {
        s.attach_quick_note(&id, meeting_id.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn quick_note_versions(app: AppHandle, id: String) -> Result<Vec<QuickNoteVersionInfo>> {
    read(app, move |s| s.quick_note_versions(&id)).await
}

#[tauri::command]
pub async fn quick_note_version(app: AppHandle, id: String, version: u32) -> Result<Value> {
    read(app, move |s| s.quick_note_version(&id, version)).await
}

#[tauri::command]
pub async fn restore_quick_note_version(
    app: AppHandle,
    id: String,
    version: u32,
) -> Result<QuickNote> {
    change(app, move |s| s.restore_quick_note_version(&id, version)).await
}

#[tauri::command]
pub async fn quick_desk(app: AppHandle) -> Result<QuickDesk> {
    read(app, |s| s.quick_desk()).await
}

#[tauri::command]
pub async fn save_quick_desk(app: AppHandle, desk: QuickDesk) -> Result<()> {
    blocking(move || {
        // Closing the tab of an empty note removes it.
        if app.state::<App>().engine.store.save_quick_desk(&desk)? {
            let _ = app.emit("quick-notes-changed", ());
        }
        Ok(())
    })
    .await
}

/// Only for a file that a person dropped on the window or chose in a panel.
#[tauri::command]
pub async fn add_quick_note_file(
    app: AppHandle,
    note_id: String,
    path: String,
) -> Result<NoteFile> {
    blocking(move || {
        let (name, data) = notes::chosen_file(&app, Path::new(&path))?;
        let store = &app.state::<App>().engine.store;
        store.add_quick_note_file(&note_id, &name, data)
    })
    .await
}

#[tauri::command]
pub async fn add_quick_note_picture(
    app: AppHandle,
    note_id: String,
    data: String,
) -> Result<NoteFile> {
    read(app, move |s| {
        s.add_quick_note_picture(&note_id, &notes::decode(&data)?)
    })
    .await
}

/// The picture as an address the page can show.
#[tauri::command]
pub async fn quick_note_picture(app: AppHandle, note_id: String, id: String) -> Result<String> {
    read(app, move |s| {
        Ok(notes::address(&s.quick_note_picture(&note_id, &id)?))
    })
    .await
}

/// Asks where, and writes a readable copy there and nowhere else.
#[tauri::command]
pub async fn save_quick_note_file(app: AppHandle, note_id: String, id: String) -> Result<()> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        let name = store.quick_note_file_name(&note_id, &id)?;
        notes::save_copy(&app, &name, || store.quick_note_file(&note_id, &id))
    })
    .await
}
