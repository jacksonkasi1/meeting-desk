use super::blocking;
use crate::{ai_apps, state::App};
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};

/// What a person copies into an AI app, and which apps are connected.
#[tauri::command]
pub async fn ai_apps_info(app: AppHandle) -> Result<AiAppsInfo> {
    blocking(move || ai_apps::info(&app.state::<App>())).await
}

/// Apart from the other settings, so that a page with old ones can never open
/// the meetings again.
#[tauri::command]
pub async fn set_ai_apps_access(app: AppHandle, access: AiAppsAccess) -> Result<Settings> {
    blocking(move || {
        let state = app.state::<App>();
        let store = &state.engine.store;
        let access = access.checked();
        // Before saving: what is switched off ends even if that fails.
        state.ai_apps.apply(access)?;
        let saved = store.change_settings(|settings| settings.ai_apps = access);
        if saved.is_err() {
            // Never more open than the settings say.
            let _ = state.ai_apps.apply(AiAppsAccess::default());
        }
        let _ = app.emit("settings-changed", ());
        saved
    })
    .await
}
