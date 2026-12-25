//! Listening to a meeting again. The page never gets the sound itself, only
//! how far it is.

use super::blocking;
use crate::state::App;
use md_audio::Start;
use md_types::*;
use tauri::{AppHandle, Manager};

/// Not while recording, so that it is not picked up by the microphone.
fn not_recording(state: &App) -> Result<()> {
    if state.engine.recording_status().is_some() {
        return Err(AppError::new(
            ErrorCode::InvalidState,
            "Playback is off while recording, so it is not picked up by the microphone.",
        ));
    }
    Ok(())
}

/// Plays the whole meeting from a place, or goes on with it there.
#[tauri::command]
pub async fn play_meeting(
    app: AppHandle,
    meeting_id: String,
    from_ms: i64,
    speed: f32,
) -> Result<Playback> {
    blocking(move || {
        let state = app.state::<App>();
        not_recording(&state)?;
        if let Some(going) = state.player.go_on(&meeting_id, from_ms, speed) {
            return going;
        }
        state.player.play(Start {
            sound: Box::new(state.engine.meeting_sound(&meeting_id)?),
            meeting_id,
            passage_id: None,
            from_ms,
            until_ms: None,
            speed,
        })
    })
    .await
}

/// Plays one passage and stops after it.
#[tauri::command]
pub async fn play_segment(app: AppHandle, id: String, speed: Option<f32>) -> Result<Playback> {
    blocking(move || {
        let state = app.state::<App>();
        not_recording(&state)?;
        let passage = state.engine.passage_sound(&id)?;
        state.player.play(Start {
            meeting_id: passage.meeting_id,
            passage_id: Some(id),
            sound: Box::new(passage.sound),
            from_ms: passage.from_ms,
            until_ms: Some(passage.until_ms),
            speed: speed.unwrap_or(1.0),
        })
    })
    .await
}

#[tauri::command]
pub async fn pause_playback(app: AppHandle) -> Result<()> {
    blocking(move || {
        app.state::<App>().player.pause();
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn set_playback_speed(app: AppHandle, speed: f32) -> Result<()> {
    blocking(move || {
        app.state::<App>().player.set_speed(speed);
        Ok(())
    })
    .await
}

/// What is loaded, for a page that opens while something plays.
#[tauri::command]
pub async fn playback_state(app: AppHandle) -> Result<Option<Playback>> {
    blocking(move || Ok(app.state::<App>().player.state())).await
}

#[tauri::command]
pub async fn stop_playback(app: AppHandle) -> Result<()> {
    blocking(move || {
        app.state::<App>().player.stop();
        Ok(())
    })
    .await
}

/// Erases the recording of a meeting for good and keeps its words.
#[tauri::command]
pub async fn delete_meeting_audio(app: AppHandle, meeting_id: String) -> Result<()> {
    blocking(move || {
        let state = app.state::<App>();
        state.player.stop_meeting(&meeting_id);
        state.engine.delete_audio(&meeting_id)
    })
    .await
}
