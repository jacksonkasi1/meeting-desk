use super::blocking;
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Manager};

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

/// Only proposes changes. The person sees them before anything happens.
#[tauri::command]
pub async fn plan_library(app: AppHandle, request: String) -> Result<LibraryPlan> {
    blocking(move || app.state::<App>().engine.plan_library(&request)).await
}

#[tauri::command]
pub async fn cancel_library_plan(app: AppHandle) -> Result<()> {
    blocking(move || {
        app.state::<App>().engine.cancel_library_plan();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn apply_library_plan(app: AppHandle, plan: LibraryPlan) -> Result<()> {
    blocking(move || app.state::<App>().engine.apply_library_plan(plan)).await
}
