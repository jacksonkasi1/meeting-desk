use super::blocking;
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};

/// Installed models, and what is left of those that are not: anything that
/// takes space. The ones inside the app cannot be removed, so they are left out.
fn models_on_disk(state: &App) -> Result<Vec<StoredModel>> {
    let settings = state.engine.store.settings()?;
    let all = state.models.models(&settings).into_iter();
    Ok(all
        .filter(|m| !m.descriptor.bundled)
        .filter(|m| m.disk_bytes > 0 || m.status == ModelStatus::Installed)
        .map(|m| StoredModel {
            active: m.active && m.status == ModelStatus::Installed,
            id: m.descriptor.id,
            name: m.descriptor.name,
            purpose: m.descriptor.purpose,
            bytes: m.disk_bytes,
        })
        .collect())
}

#[tauri::command]
pub async fn storage_report(app: AppHandle) -> Result<StorageReport> {
    blocking(move || {
        let state = app.state::<App>();
        state.engine.storage_report(models_on_disk(&state)?)
    })
    .await
}

/// The window asks the person first.
#[tauri::command]
pub async fn clean_storage(app: AppHandle, kind: StorageKind) -> Result<Cleaned> {
    blocking(move || {
        let cleaned = app.state::<App>().engine.clean(kind);
        if kind == StorageKind::Index {
            // Searching by meaning is off now.
            let _ = app.emit("settings-changed", ());
        }
        cleaned
    })
    .await
}
