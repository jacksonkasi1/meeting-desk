//! Who turns speech into words. Each decision has its own command, as in
//! `online`, so that a page with old settings can never switch a service on.
//! No command gives a key back.

use super::blocking;
use super::online::{change, check_internet};
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

/// Asks nobody: only what is saved on this Mac.
#[tauri::command]
pub async fn voice_services(handle: AppHandle) -> Result<Vec<VoiceServiceInfo>> {
    blocking(move || {
        let info = |service| {
            Ok(VoiceServiceInfo {
                service,
                ready: is_ready(&handle, service)?,
            })
        };
        VoiceService::ALL.into_iter().map(info).collect()
    })
    .await
}

fn is_ready(handle: &AppHandle, service: VoiceService) -> Result<bool> {
    let store = &handle.state::<App>().engine.store;
    if service.needs_key() {
        return Ok(store.voice_key(service)?.is_some());
    }
    Ok(store
        .settings()?
        .online
        .connected
        .contains(&OnlineApp::Codex))
}

/// None is the speech model on this Mac, which is always allowed. For a
/// service the person was told that sound is sent there, and agreed.
#[tauri::command]
pub async fn choose_voice_service(
    handle: AppHandle,
    service: Option<VoiceService>,
) -> Result<Settings> {
    blocking(move || {
        if let Some(service) = service {
            check_internet(&handle)?;
            if !is_ready(&handle, service)? {
                return Err(not_ready(service));
            }
        }
        change(&handle, |s| s.voice = service)
    })
    .await
}

fn not_ready(service: VoiceService) -> AppError {
    let name = service.name();
    let (message, action) = if service.needs_key() {
        (
            format!("There is no key for {name}."),
            "Add your key first.",
        )
    } else {
        (format!("{name} is not connected."), "Connect it first.")
    };
    AppError::new(ErrorCode::InvalidState, message).with_action(action)
}

/// Asks the service whether the key works, then keeps it. Does not switch the
/// service on.
#[tauri::command]
pub async fn save_voice_key(handle: AppHandle, service: VoiceService, key: String) -> Result<()> {
    let key = Zeroizing::new(key);
    blocking(move || {
        check_internet(&handle)?;
        let key = key.trim();
        md_online::voice::check_key(service, key)?;
        let store = &handle.state::<App>().engine.store;
        store.set_voice_key(service, Some(key))?;
        let _ = handle.emit("settings-changed", ());
        Ok(())
    })
    .await
}

/// Goes back to this Mac if that service was in use.
#[tauri::command]
pub async fn remove_voice_key(handle: AppHandle, service: VoiceService) -> Result<Settings> {
    blocking(move || {
        // First, so that it is never left chosen without a key.
        let saved = change(&handle, |s| {
            s.voice.take_if(|v| *v == service);
        })?;
        let store = &handle.state::<App>().engine.store;
        store.set_voice_key(service, None)?;
        Ok(saved)
    })
    .await
}
