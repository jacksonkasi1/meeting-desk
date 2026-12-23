use super::blocking;
use crate::{platform, state::App};
use md_types::*;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn list_meetings(app: AppHandle, query: MeetingQuery) -> Result<Vec<MeetingListItem>> {
    blocking(move || app.state::<App>().engine.store.list_meetings(&query)).await
}

#[tauri::command]
pub async fn rename_meeting(app: AppHandle, id: String, title: String) -> Result<()> {
    blocking(move || {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Enter a title of up to 200 characters.",
            ));
        }
        let engine = &app.state::<App>().engine;
        engine.store.rename_meeting(&id, title)?;
        if engine
            .recording_status()
            .is_some_and(|s| s.meeting_id == id)
        {
            engine.rename_recording(title);
        }
        let _ = app.emit("meetings-changed", ());
        let _ = app.emit("jobs-changed", ());
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn delete_meeting(app: AppHandle, id: String) -> Result<()> {
    blocking(move || app.state::<App>().engine.delete_meeting(&id)).await
}

#[tauri::command]
pub async fn meeting_overview(app: AppHandle, id: String) -> Result<MeetingOverview> {
    blocking(move || app.state::<App>().engine.store.meeting_overview(&id)).await
}

/// Shows the encrypted files in Finder. Only the id comes from the window.
#[tauri::command]
pub async fn reveal_meeting_audio(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        platform::reveal_in_finder(&app.state::<App>().engine.store.audio_folder(&id)?)
    })
    .await
}

#[tauri::command]
pub async fn finish_review(app: AppHandle, id: String) -> Result<Meeting> {
    blocking(move || app.state::<App>().engine.finish_review(&id)).await
}

#[tauri::command]
pub async fn pick_audio_files(app: AppHandle) -> Result<Vec<String>> {
    blocking(move || {
        let files = app
            .dialog()
            .file()
            .set_title("Import audio")
            .add_filter("Audio", &["wav", "mp3", "m4a", "mp4", "aac", "flac"])
            .blocking_pick_files()
            .unwrap_or_default();
        let files = files.into_iter().filter_map(|f| f.into_path().ok());
        let state = app.state::<App>();
        let mut picked = state.picked();
        Ok(files
            .filter_map(|f| {
                let name = f.to_str()?.to_owned();
                picked.insert(f);
                Some(name)
            })
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn import_audio(
    app: AppHandle,
    path: String,
    language: Option<String>,
    separate_channels: bool,
) -> Result<Meeting> {
    blocking(move || {
        let state = app.state::<App>();
        // The end-to-end test cannot use the system's open panel.
        if !cfg!(feature = "dev-harness") && !state.picked().contains(Path::new(&path)) {
            return Err(AppError::new(
                ErrorCode::InvalidInput,
                "Choose the file with Import Audio.",
            ));
        }
        state
            .engine
            .import(Path::new(&path), language, separate_channels)
    })
    .await
}

#[tauri::command]
pub async fn list_jobs(app: AppHandle) -> Result<Vec<Job>> {
    blocking(move || app.state::<App>().engine.store.jobs()).await
}

#[tauri::command]
pub async fn cancel_job(app: AppHandle, id: String) -> Result<()> {
    blocking(move || app.state::<App>().engine.cancel(&id)).await
}

#[tauri::command]
pub async fn retry_job(app: AppHandle, id: String) -> Result<()> {
    blocking(move || app.state::<App>().engine.retry(&id)).await
}

#[tauri::command]
pub async fn transcribe_again(app: AppHandle, meeting_id: String) -> Result<()> {
    blocking(move || app.state::<App>().engine.enqueue(&meeting_id).map(|_| ())).await
}
