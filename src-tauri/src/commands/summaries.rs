use super::blocking;
use crate::state::App;
use md_types::*;
use serde_json::Value;
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub async fn get_summary(app: AppHandle, meeting_id: String) -> Result<MeetingSummary> {
    blocking(move || app.state::<App>().engine.summary(&meeting_id)).await
}

#[tauri::command]
pub async fn summarize_meeting(app: AppHandle, meeting_id: String) -> Result<()> {
    blocking(move || app.state::<App>().engine.summarise(&meeting_id)).await
}

#[tauri::command]
pub async fn cancel_summary(app: AppHandle, meeting_id: String) -> Result<()> {
    blocking(move || app.state::<App>().engine.cancel_summary(&meeting_id)).await
}

/// Meetings that were never summarised.
#[tauri::command]
pub async fn summary_backlog(app: AppHandle) -> Result<SummaryBacklog> {
    blocking(move || app.state::<App>().engine.summary_backlog()).await
}

#[tauri::command]
pub async fn summarize_all(app: AppHandle) -> Result<()> {
    blocking(move || app.state::<App>().engine.summarise_all()).await
}

#[tauri::command]
pub async fn cancel_summarize_all(app: AppHandle) -> Result<()> {
    blocking(move || app.state::<App>().engine.cancel_summarise_all()).await
}

/// The summary as a text that a person can change.
#[tauri::command]
pub async fn get_summary_document(app: AppHandle, meeting_id: String) -> Result<SummaryDocument> {
    blocking(move || {
        app.state::<App>()
            .engine
            .store
            .summary_document(&meeting_id)
    })
    .await
}

/// `revision` is that of the summary the person saw and changed.
#[tauri::command]
pub async fn save_summary_document(
    app: AppHandle,
    meeting_id: String,
    doc: Value,
    revision: i64,
) -> Result<SummarySaved> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        let saved = store.save_summary_document(&meeting_id, &doc, revision)?;
        let _ = app.emit("summaries-changed", ());
        Ok(saved)
    })
    .await
}

/// All that an earlier summary says. Changes nothing.
#[tauri::command]
pub async fn summary_version(app: AppHandle, meeting_id: String, id: i64) -> Result<Value> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        store.summary_version(&meeting_id, id)
    })
    .await
}

#[tauri::command]
pub async fn restore_summary_version(
    app: AppHandle,
    meeting_id: String,
    id: i64,
) -> Result<SummaryDocument> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        let restored = store.restore_summary_version(&meeting_id, id)?;
        let _ = app.emit("summaries-changed", ());
        Ok(restored)
    })
    .await
}

/// The text that a proposed change would leave. Changes nothing.
#[tauri::command]
pub async fn preview_summary(
    app: AppHandle,
    meeting_id: String,
    after: SummaryContent,
) -> Result<Value> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        store.preview_summary(&meeting_id, &after)
    })
    .await
}
