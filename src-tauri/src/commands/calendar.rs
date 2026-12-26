use super::blocking;
use crate::{mac_calendar, platform, state::App};
use md_types::*;
use tauri::{AppHandle, Manager};

/// Whether macOS lets the app read the Calendar. Never asks.
#[tauri::command]
pub fn calendar_permission() -> MicPermission {
    mac_calendar::permission()
}

#[tauri::command]
pub async fn request_calendar_permission() -> Result<MicPermission> {
    blocking(|| Ok(mac_calendar::request_permission())).await
}

#[tauri::command]
pub fn open_calendar_settings() -> Result<()> {
    platform::open_calendar_settings()
}

/// The events of the Mac's Calendar between two moments of one day. Refused
/// unless a person turned this on in Settings; nothing of them is kept.
#[tauri::command]
pub async fn calendar_events(
    app: AppHandle,
    from_ms: i64,
    to_ms: i64,
) -> Result<Vec<CalendarEvent>> {
    blocking(move || {
        if !app.state::<App>().engine.store.settings()?.mac_calendar {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "The Calendar of this Mac is not shown.",
            )
            .with_action("Turn it on in Settings, General."));
        }
        mac_calendar::events(from_ms, to_ms)
    })
    .await
}
