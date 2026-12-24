use super::blocking;
use crate::platform;
use crate::state::App;
use md_types::*;
use std::sync::Arc;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

fn changed(app: &AppHandle) {
    let _ = app.emit("models-changed", ());
}

#[tauri::command]
pub async fn list_models(app: AppHandle) -> Result<Vec<ModelInfo>> {
    blocking(move || {
        let state = app.state::<App>();
        Ok(state.models.models(&state.engine.store.settings()?))
    })
    .await
}

#[tauri::command]
pub async fn download_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        let state = app.state::<App>();
        let allowed = !state.engine.store.settings()?.block_network;
        let handle = app.clone();
        state
            .models
            .download(&id, allowed, Arc::new(move || changed(&handle)))
    })
    .await
}

#[tauri::command]
pub async fn cancel_download(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        app.state::<App>().models.cancel_download(&id);
        changed(&app);
        Ok(())
    })
    .await
}

/// Imports model files or a folder prepared on another computer.
#[tauri::command]
pub async fn import_model(app: AppHandle) -> Result<Option<ModelInfo>> {
    blocking(move || {
        let picked = app
            .dialog()
            .file()
            .set_title("Import a model file")
            .add_filter("AI model", &["bin", "gguf", "onnx"])
            .blocking_pick_file()
            .and_then(|f| f.into_path().ok());
        let Some(path) = picked else { return Ok(None) };
        let info = app.state::<App>().models.import(&path)?;
        changed(&app);
        Ok(Some(info))
    })
    .await
}

#[tauri::command]
pub async fn verify_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        let result = app.state::<App>().models.verify(&id);
        changed(&app);
        result
    })
    .await
}

/// Shows the model's files in Finder. Only the id comes from the window.
#[tauri::command]
pub async fn reveal_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || platform::reveal_in_finder(&app.state::<App>().models.folder(&id)?)).await
}

fn home(app: &AppHandle) -> Result<std::path::PathBuf> {
    app.path()
        .home_dir()
        .map_err(|_| AppError::internal("The home folder was not found"))
}

/// Models that other apps have already downloaded to this Mac.
#[tauri::command]
pub async fn local_models(app: AppHandle) -> Result<LocalModels> {
    blocking(move || Ok(app.state::<App>().models.local_models(&home(&app)?))).await
}

/// Adds one of them and uses it at once. One that does not work here is
/// taken out again, and the model in use stays.
#[tauri::command]
pub async fn use_local_model(app: AppHandle, id: String) -> Result<ModelInfo> {
    blocking(move || {
        let models = &app.state::<App>().models;
        let info = models.add_local(&home(&app)?, &id)?;
        let id = &info.descriptor.id;
        let result = activate(&app, id);
        if result.is_err() && info.unverified {
            let _ = models.remove(id);
        }
        changed(&app);
        result.map(|()| info)
    })
    .await
}

/// The new model must load successfully before it replaces the current one,
/// so a failure leaves the working configuration in place. A summary model is
/// loaded only when nothing more urgent needs the memory.
fn activate(app: &AppHandle, id: &str) -> Result<()> {
    let state = app.state::<App>();
    let store = &state.engine.store;
    let info = state
        .models
        .models(&store.settings()?)
        .into_iter()
        .find(|m| m.descriptor.id == id)
        .ok_or_else(|| AppError::new(ErrorCode::ModelMissing, "This model is not installed."))?;
    let save = || {
        let mut settings = store.settings()?;
        match info.descriptor.purpose {
            ModelPurpose::SpeechToText => settings.speech_model = id.into(),
            ModelPurpose::SpeakerDiarization => settings.speaker_model = id.into(),
            ModelPurpose::Summary => settings.summary_model = id.into(),
            // There is only one, so there is nothing to choose.
            ModelPurpose::VoiceActivity => return Ok(()),
        }
        store.save_settings(&settings)
    };
    if info.descriptor.purpose == ModelPurpose::Summary {
        state.models.verify(id)?;
        state.engine.try_summary_model(id, save)?;
    } else {
        state.models.validate_activation(id)?;
        save()?;
    }
    state.engine.settings_changed();
    changed(app);
    let _ = app.emit("settings-changed", ());
    Ok(())
}

#[tauri::command]
pub async fn activate_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || activate(&app, &id)).await
}

#[tauri::command]
pub async fn unload_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        app.state::<App>().models.unload(&id)?;
        changed(&app);
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn remove_model(app: AppHandle, id: String) -> Result<()> {
    blocking(move || {
        let state = app.state::<App>();
        let settings = state.engine.store.settings()?;
        let needed = |m: &ModelInfo| m.descriptor.id == id && (m.active || m.loaded);
        // Between two sentences the model looks idle, but is still needed.
        if state.engine.is_busy() && state.models.models(&settings).iter().any(needed) {
            return Err(
                AppError::new(ErrorCode::InvalidState, "This model is in use right now.")
                    .with_action("Try again when the recording and its transcript are finished."),
            );
        }
        let next = state.models.replacement(&settings, &id);
        state.models.remove(&id)?;
        // Never a condition for removing: with none left, the choice stays
        // empty until the user downloads one.
        let store = &state.engine.store;
        if let Some(next) = next {
            let mut settings = store.settings()?;
            let chosen = if settings.speech_model == id {
                Some(&mut settings.speech_model)
            } else if settings.speaker_model == id {
                Some(&mut settings.speaker_model)
            } else if settings.summary_model == id {
                Some(&mut settings.summary_model)
            } else {
                None
            };
            if let Some(chosen) = chosen {
                *chosen = next;
                store.save_settings(&settings)?;
                let _ = app.emit("settings-changed", ());
            }
        }
        changed(&app);
        Ok(())
    })
    .await
}
