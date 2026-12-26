use super::blocking;
use crate::{platform, state::App};
use md_audio::Capture;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub async fn list_input_devices() -> Result<Vec<InputDevice>> {
    blocking(md_audio::input_devices).await
}

#[tauri::command]
pub fn mic_permission() -> MicPermission {
    md_audio::mic_permission()
}

#[tauri::command]
pub async fn request_mic_permission() -> Result<MicPermission> {
    blocking(|| Ok(md_audio::request_mic_permission())).await
}

#[tauri::command]
pub fn open_mic_settings() -> Result<()> {
    platform::open_microphone_settings()
}

#[tauri::command]
pub fn computer_sound_permission() -> MicPermission {
    md_audio::computer_permission()
}

#[tauri::command]
pub async fn request_computer_sound_permission() -> Result<MicPermission> {
    blocking(|| Ok(md_audio::request_computer_permission())).await
}

#[tauri::command]
pub fn open_computer_sound_settings() -> Result<()> {
    platform::open_computer_sound_settings()
}

/// Opens the microphones to show levels. Nothing is kept.
#[tauri::command]
pub async fn start_mic_test(app: AppHandle, sources: Vec<TrackSource>) -> Result<()> {
    blocking(move || {
        let state = app.state::<App>();
        let mut test = state.mic_test();
        // Close the old streams first; a device may allow only one.
        *test = None;
        if !sources.is_empty() {
            *test = Some(Capture::open(&sources)?);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn mic_test_levels(app: AppHandle) -> Result<Vec<TrackLevel>> {
    blocking(move || {
        Ok(app
            .state::<App>()
            .mic_test()
            .as_ref()
            .map(Capture::levels)
            .unwrap_or_default())
    })
    .await
}

#[tauri::command]
pub async fn stop_mic_test(app: AppHandle) -> Result<()> {
    blocking(move || {
        *app.state::<App>().mic_test() = None;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn start_recording(
    app: AppHandle,
    title: String,
    sources: Vec<TrackSource>,
    language: Option<String>,
) -> Result<RecordingStatus> {
    blocking(move || {
        let state = app.state::<App>();
        *state.mic_test() = None;
        state.player.stop();
        let status = state.engine.start_recording(&title, &sources, language)?;
        remember_sources(&app, sources);
        Ok(status)
    })
    .await
}

/// Records a finished meeting further. Its title and language stay.
#[tauri::command]
pub async fn record_more(
    app: AppHandle,
    meeting_id: String,
    sources: Vec<TrackSource>,
) -> Result<RecordingStatus> {
    blocking(move || {
        let state = app.state::<App>();
        *state.mic_test() = None;
        state.player.stop();
        let status = state.engine.record_more(&meeting_id, &sources)?;
        remember_sources(&app, sources);
        Ok(status)
    })
    .await
}

/// Only remembers the microphones; they are already recording.
/// Whether the sound of the Mac is recorded has a setting of its own.
fn remember_sources(app: &AppHandle, mut sources: Vec<TrackSource>) {
    sources.retain(|s| !s.is_computer());
    let state = app.state::<App>();
    let store = &state.engine.store;
    let saved = store.settings().and_then(|settings| {
        if settings.sources == sources {
            return Ok(());
        }
        store.change_settings(|settings| settings.sources = sources.clone())?;
        let _ = app.emit("settings-changed", ());
        Ok(())
    });
    if let Err(e) = saved {
        log::warn!("the chosen microphones were not remembered: {:?}", e.code);
    }
}

#[tauri::command]
pub async fn set_recording_language(
    app: AppHandle,
    language: Option<String>,
) -> Result<RecordingStatus> {
    blocking(move || app.state::<App>().engine.set_recording_language(language)).await
}

#[tauri::command]
pub async fn set_recording_sources(
    app: AppHandle,
    sources: Vec<TrackSource>,
) -> Result<RecordingStatus> {
    blocking(move || {
        let status = app.state::<App>().engine.set_recording_sources(&sources)?;
        remember_sources(&app, sources);
        Ok(status)
    })
    .await
}

#[tauri::command]
pub async fn pause_recording(app: AppHandle) -> Result<RecordingStatus> {
    blocking(move || app.state::<App>().engine.pause_recording()).await
}

#[tauri::command]
pub async fn resume_recording(app: AppHandle) -> Result<RecordingStatus> {
    blocking(move || app.state::<App>().engine.resume_recording()).await
}

/// Records silence in place of the microphones, or their sound again. What
/// the Mac plays is recorded either way.
#[tauri::command]
pub async fn set_recording_muted(app: AppHandle, muted: bool) -> Result<RecordingStatus> {
    blocking(move || app.state::<App>().engine.mute_recording(muted)).await
}

#[tauri::command]
pub async fn stop_recording(app: AppHandle) -> Result<Meeting> {
    blocking(move || app.state::<App>().engine.stop_recording()).await
}

#[tauri::command]
pub async fn live_transcript(app: AppHandle, meeting_id: String) -> Result<Option<LiveTranscript>> {
    blocking(move || Ok(app.state::<App>().engine.live_transcript(&meeting_id))).await
}

#[tauri::command]
pub async fn recording_status(app: AppHandle) -> Result<Option<RecordingStatus>> {
    blocking(move || Ok(app.state::<App>().engine.recording_status())).await
}
