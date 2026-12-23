//! Microphone listing and error wording.

use handy_recorder::{Error, ErrorKind};
use md_types::{AppError, ErrorCode, InputDevice, Result};

pub fn input_devices() -> Result<Vec<InputDevice>> {
    let devices = handy_recorder::list_input_devices().map_err(|e| app_error(&e))?;
    Ok(devices
        .into_iter()
        .filter(|d| !crate::computer::is_own_device(&d.id))
        .filter(|d| !d.is_monitor && d.channels != Some(0))
        .map(|d| InputDevice {
            name: display_name(&d.name, d.occurrence),
            id: d.id,
            channels: d.channels.unwrap_or(1),
            is_default: d.is_default,
        })
        .collect())
}

/// Tells apart two microphones of the same model.
pub fn display_name(name: &str, occurrence: u32) -> String {
    if occurrence == 0 {
        name.to_owned()
    } else {
        format!("{name} ({})", occurrence + 1)
    }
}

/// Plain wording for a capture failure. The platform's detail is dropped: it
/// can contain device names, which often contain people's names.
pub fn app_error(error: &Error) -> AppError {
    let unavailable = |message: &str, action: &str| {
        AppError::new(ErrorCode::DeviceUnavailable, message).with_action(action)
    };
    match error.kind() {
        ErrorKind::PermissionDenied => permission_error(),
        ErrorKind::DeviceUnavailable | ErrorKind::DeviceLost => unavailable(
            "The microphone is not connected.",
            "Reconnect it or choose another microphone.",
        ),
        ErrorKind::DeviceBusy => unavailable(
            "Another application has exclusive use of the microphone.",
            "Close the other application and try again.",
        ),
        ErrorKind::OpenTimedOut | ErrorKind::NoAudio | ErrorKind::Stalled => unavailable(
            "The microphone is not delivering audio.",
            "Reconnect it or choose another microphone.",
        ),
        ErrorKind::UnsupportedFormat | ErrorKind::InvalidChannel => unavailable(
            "This microphone's audio format is not supported.",
            "Choose another microphone.",
        ),
        _ => unavailable(
            "The microphone could not be used.",
            "Reconnect it or choose another microphone.",
        ),
    }
}

pub fn permission_error() -> AppError {
    AppError::new(
        ErrorCode::PermissionDenied,
        "Meeting Desk does not have microphone access.",
    )
    .with_action("Allow it in System Settings, Privacy & Security, Microphone.")
}
