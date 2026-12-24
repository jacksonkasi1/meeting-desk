use super::blocking;
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn list_trash(app: AppHandle) -> Result<Vec<TrashedMeeting>> {
    blocking(move || app.state::<App>().engine.store.trash()).await
}

#[tauri::command]
pub async fn restore_meeting(app: AppHandle, id: String) -> Result<Meeting> {
    blocking(move || app.state::<App>().engine.restore_meeting(&id)).await
}

/// Deletes for good. Only what is in the Trash, and only what a person was
/// asked about: something else may have got there since.
#[tauri::command]
pub async fn delete_trashed(app: AppHandle, ids: Vec<String>) -> Result<()> {
    blocking(move || app.state::<App>().engine.delete_trashed(&ids)).await
}
