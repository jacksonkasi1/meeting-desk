use super::blocking;
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};

/// Changes something about folders, then has the window reload its lists.
async fn change<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&App) -> Result<T> + Send + 'static,
) -> Result<T> {
    blocking(move || {
        let result = f(&app.state::<App>())?;
        let _ = app.emit("meetings-changed", ());
        Ok(result)
    })
    .await
}

#[tauri::command]
pub async fn list_folders(app: AppHandle) -> Result<Vec<Folder>> {
    blocking(move || app.state::<App>().engine.store.folders()).await
}

#[tauri::command]
pub async fn create_folder(app: AppHandle, name: String) -> Result<Folder> {
    change(app, move |s| s.engine.store.create_folder(&name)).await
}

#[tauri::command]
pub async fn rename_folder(app: AppHandle, id: String, name: String) -> Result<()> {
    change(app, move |s| s.engine.store.rename_folder(&id, &name)).await
}

/// Names that are not in the lists of icons and colours are refused.
#[tauri::command]
pub async fn set_folder_look(
    app: AppHandle,
    id: String,
    icon: FolderIcon,
    color: FolderColor,
) -> Result<()> {
    change(app, move |s| {
        s.engine.store.set_folder_look(&id, icon, color)
    })
    .await
}

#[tauri::command]
pub async fn delete_folder(app: AppHandle, id: String) -> Result<()> {
    change(app, move |s| s.engine.store.delete_folder(&id)).await
}

#[tauri::command]
pub async fn set_meeting_folder(
    app: AppHandle,
    meeting_id: String,
    folder_id: Option<String>,
) -> Result<Meeting> {
    change(app, move |s| {
        let store = &s.engine.store;
        store.set_meeting_folder(&meeting_id, folder_id.as_deref())
    })
    .await
}
