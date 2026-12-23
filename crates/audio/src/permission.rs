//! macOS microphone permission.

use handy_recorder::Permission;
use md_types::MicPermission;

/// Reads the current status. Never prompts.
pub fn mic_permission() -> MicPermission {
    match handy_recorder::permission_status() {
        Permission::Denied => MicPermission::Denied,
        Permission::NotDetermined => MicPermission::NotDetermined,
        // Platforms without an up-front answer report denial when opening.
        _ => MicPermission::Granted,
    }
}

/// Shows the macOS prompt when the user has not decided yet and waits for the
/// answer. Call it from a worker thread, never the main thread. The app's
/// Info.plist must contain `NSMicrophoneUsageDescription`, or macOS ends the
/// process.
pub fn request_mic_permission() -> MicPermission {
    #[cfg(target_os = "macos")]
    if mic_permission() == MicPermission::NotDetermined {
        prompt();
    }
    // The system's own status is the answer, not what the callback claimed.
    mic_permission()
}

#[cfg(target_os = "macos")]
fn prompt() {
    use std::{sync::mpsc, time::Duration};

    use block2::RcBlock;
    use objc2::runtime::Bool;
    use objc2_av_foundation::{AVCaptureDevice, AVMediaTypeAudio};

    /// Long enough for a person to be away from the desk; bounded so a lost
    /// callback cannot hold the thread for good.
    const LONGEST_WAIT: Duration = Duration::from_secs(10 * 60);

    // SAFETY: an immutable framework constant.
    let Some(audio) = (unsafe { AVMediaTypeAudio }) else {
        return;
    };
    let (tx, rx) = mpsc::channel();
    let answered = RcBlock::new(move |_granted: Bool| {
        let _ = tx.send(());
    });
    // SAFETY: the media type is audio, as the method requires, and the block
    // owns everything it touches; the framework copies it before returning.
    unsafe { AVCaptureDevice::requestAccessForMediaType_completionHandler(audio, &answered) };
    let _ = rx.recv_timeout(LONGEST_WAIT);
}
