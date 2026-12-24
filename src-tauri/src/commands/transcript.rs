use super::blocking;
use crate::state::App;
use md_store::Store;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub async fn get_transcript(app: AppHandle, meeting_id: String) -> Result<Transcript> {
    blocking(move || app.state::<App>().engine.store.transcript(&meeting_id)).await
}

/// Makes one change to a transcript and returns the result. Its summary may
/// be outdated now.
async fn edit(
    app: AppHandle,
    change: impl FnOnce(&Store) -> Result<String> + Send + 'static,
) -> Result<Transcript> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        let meeting = change(store)?;
        let _ = app.emit("summaries-changed", ());
        store.transcript(&meeting)
    })
    .await
}

#[tauri::command]
pub async fn edit_segment(app: AppHandle, id: String, text: String) -> Result<Transcript> {
    edit(app, move |store| store.edit_segment(&id, &text)).await
}

#[tauri::command]
pub async fn reassign_segment(
    app: AppHandle,
    id: String,
    speaker_id: Option<String>,
) -> Result<Transcript> {
    edit(app, move |store| {
        store.reassign_segment(&id, speaker_id.as_deref())
    })
    .await
}

#[tauri::command]
pub async fn reassign_to_new_speaker(
    app: AppHandle,
    id: String,
    name: String,
) -> Result<Transcript> {
    edit(app, move |store| store.reassign_to_new_speaker(&id, &name)).await
}

#[tauri::command]
pub async fn set_segment_flag(app: AppHandle, id: String, flagged: bool) -> Result<Transcript> {
    edit(app, move |store| store.set_flag(&id, flagged)).await
}

#[tauri::command]
pub async fn rename_speaker(app: AppHandle, id: String, name: String) -> Result<Transcript> {
    edit(app, move |store| store.rename_speaker(&id, &name)).await
}

#[tauri::command]
pub async fn merge_speakers(
    app: AppHandle,
    from_id: String,
    into_id: String,
) -> Result<Transcript> {
    edit(app, move |store| store.merge_speakers(&from_id, &into_id)).await
}

#[tauri::command]
pub async fn undo_edit(app: AppHandle, meeting_id: String) -> Result<Transcript> {
    edit(app, move |store| {
        store.undo(&meeting_id)?;
        Ok(meeting_id)
    })
    .await
}

#[tauri::command]
pub async fn list_transcript_versions(
    app: AppHandle,
    meeting_id: String,
) -> Result<Vec<TranscriptVersionInfo>> {
    blocking(move || {
        let state = app.state::<App>();
        let store = &state.engine.store;
        let mut versions = store.list_transcript_versions(&meeting_id)?;
        // Names were not always noted. Models still here know theirs.
        let known = state.models.models(&store.settings()?);
        for version in &mut versions {
            let used = [&mut version.models.speech, &mut version.models.speaker];
            for model in used.into_iter().flatten() {
                let is_it = |m: &&ModelInfo| m.descriptor.id == model.id;
                if model.name.is_none() {
                    model.name = known.iter().find(is_it).map(|m| m.descriptor.name.clone());
                }
            }
        }
        Ok(versions)
    })
    .await
}

#[tauri::command]
pub async fn get_transcript_version(
    app: AppHandle,
    meeting_id: String,
    version_id: String,
) -> Result<TranscriptVersion> {
    blocking(move || {
        app.state::<App>()
            .engine
            .store
            .transcript_version(&meeting_id, &version_id)
    })
    .await
}

#[tauri::command]
pub async fn restore_transcript_version(
    app: AppHandle,
    meeting_id: String,
    version_id: String,
) -> Result<Transcript> {
    edit(app, move |store| {
        store.restore_transcript_version(&meeting_id, &version_id)?;
        Ok(meeting_id)
    })
    .await
}

#[tauri::command]
pub async fn play_segment(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        let state = app.state::<App>();
        if state.engine.recording_status().is_some() {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "Playback is off while recording, so it is not picked up by the microphone.",
            ));
        }
        state.player.play(state.engine.segment_audio(&id)?)
    })
    .await
}

#[tauri::command]
pub async fn stop_playback(app: AppHandle) -> Result<()> {
    blocking(move || {
        app.state::<App>().player.stop();
        Ok(())
    })
    .await
}
