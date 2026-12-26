use super::blocking;
use crate::calls::Calls;
use crate::float::Msg;
use crate::{platform, state::App};
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn get_settings(app: AppHandle) -> Result<Settings> {
    blocking(move || app.state::<App>().engine.store.settings()).await
}

#[tauri::command]
pub async fn update_settings(app: AppHandle, settings: Settings) -> Result<Settings> {
    blocking(move || {
        let state = app.state::<App>();
        let store = &state.engine.store;
        let current = store.settings()?;
        let dictionary = checked_dictionary(settings.dictionary)?;
        let settings = Settings {
            voice_shortcuts: checked_shortcuts(settings.voice_shortcuts, &dictionary)?,
            dictionary,
            writing_memory: settings.writing_memory.checked()?,
            typing_check: settings.typing_check.checked(),
            max_concurrent_jobs: settings.max_concurrent_jobs.clamp(1, 2),
            ..settings
        };
        if settings.start_at_login != current.start_at_login {
            let login = app.autolaunch();
            let changed = if settings.start_at_login {
                login.enable()
            } else {
                login.disable()
            };
            changed
                .map_err(|_| AppError::internal("macOS did not allow changing the login item."))?;
        }
        // Models, storage and AI apps have their own validated commands, which
        // may have run since this page read its settings.
        let settings = store.change_settings(|now| {
            let mut next = settings.clone();
            next.speech_model.clone_from(&now.speech_model);
            next.speaker_model.clone_from(&now.speaker_model);
            next.summary_model.clone_from(&now.summary_model);
            next.search_model.clone_from(&now.search_model);
            next.ai_apps = now.ai_apps;
            next.online.clone_from(&now.online);
            next.floating.accessibility_was_allowed = now.floating.accessibility_was_allowed;
            // Chosen in the Notetaker, of which a page of settings knows nothing.
            next.floating.notetaker_on_top = now.floating.notetaker_on_top;
            *now = next;
        })?;
        if settings.block_network {
            state.models.cancel_downloads();
        }
        if online_starts_again(&current, &settings) {
            state.engine.online_changed();
        }
        state.engine.settings_changed();
        state.float.send(Msg::Settings);
        app.state::<Calls>().settings_changed();
        let _ = app.emit("settings-changed", ());
        Ok(settings)
    })
    .await
}

/// Notices from before the window was ready. Later ones arrive as events.
#[tauri::command]
pub fn early_notices(app: AppHandle) -> Vec<AppError> {
    app.state::<App>().take_early_notices()
}

#[tauri::command]
pub async fn system_info(app: AppHandle) -> Result<SystemInfo> {
    blocking(move || {
        let state = app.state::<App>();
        let store = &state.engine.store;
        let sizes = store.sizes()?;
        let memory_bytes = md_engine::total_memory();
        let recommended = state
            .models
            .models(&store.settings()?)
            .into_iter()
            .map(|m| m.descriptor)
            .find(|d| {
                d.purpose == ModelPurpose::SpeechToText
                    && d.recommended
                    && d.memory_bytes * 3 < memory_bytes
            });
        Ok(SystemInfo {
            app_version: app.package_info().version.to_string(),
            chip: platform::chip_name(),
            memory_bytes,
            live_transcript_supported: md_engine::live_supported(),
            recommended_speech_model: recommended.map(|d| d.name).unwrap_or_default(),
            storage_path: store.audio_dir().display().to_string(),
            storage_available: store.storage_available(),
            free_bytes: store.free_bytes().unwrap_or(0),
            audio_bytes: sizes.audio,
            model_bytes: state.models.disk_bytes(),
            database_bytes: sizes.database,
        })
    })
    .await
}

/// New recordings use the chosen folder. Existing audio stays where it is.
#[tauri::command]
pub async fn choose_storage_folder(app: AppHandle) -> Result<Option<Settings>> {
    blocking(move || {
        let state = app.state::<App>();
        if state.engine.recording_status().is_some() {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "Stop the recording before changing storage.",
            ));
        }
        let picked = app
            .dialog()
            .file()
            .set_title("Choose where recordings are stored")
            .blocking_pick_folder()
            .and_then(|f| f.into_path().ok());
        let Some(path) = picked else { return Ok(None) };
        state.engine.store.set_audio_dir(Some(&path))?;
        let _ = app.emit("settings-changed", ());
        state.engine.store.settings().map(Some)
    })
    .await
}

/// Whether what is written has to begin again with these settings. Blocking
/// the internet stops an online model at once. Allowing it again ends the
/// pause that summaries took when their online model was refused, which
/// otherwise lasts up to a quarter of an hour.
fn online_starts_again(before: &Settings, after: &Settings) -> bool {
    match (before.block_network, after.block_network) {
        (false, true) => true,
        (true, false) => after.online.assistant.is_some(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn allowing_the_internet_again_wakes_the_online_model() {
        let model = OnlineModel {
            app: OnlineApp::Codex,
            id: "any".into(),
            name: "Any".into(),
        };
        let with = |blocked: bool, online: bool| {
            let mut settings = Settings {
                block_network: blocked,
                ..Default::default()
            };
            settings.online.assistant = online.then(|| model.clone());
            settings
        };
        assert!(online_starts_again(&with(false, true), &with(true, true)));
        assert!(online_starts_again(&with(false, false), &with(true, false)));
        assert!(online_starts_again(&with(true, true), &with(false, true)));
        // A summary written on this Mac is not begun again for nothing.
        assert!(!online_starts_again(
            &with(true, false),
            &with(false, false)
        ));
        assert!(!online_starts_again(&with(true, true), &with(true, true)));
        assert!(!online_starts_again(&with(false, true), &with(false, true)));
    }
}
