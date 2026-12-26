//! Whether the main window fills the screen. The buttons of the window are
//! away then, and the page moves into their room.

use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{Emitter, Manager, Window};

/// What the page was told last, so that it hears only of a change.
#[derive(Default)]
pub struct FullScreen(AtomicBool);

pub const EVENT: &str = "window-full-screen";

/// Called whenever the main window changes its size, which entering and
/// leaving the full screen both do.
pub fn resized(window: &Window) {
    let Some(told) = window.try_state::<FullScreen>() else {
        return;
    };
    let now = is_full(window);
    if told.0.swap(now, Ordering::Relaxed) != now {
        let _ = window.emit_to(window.label(), EVENT, now);
    }
}

pub fn is_full(window: &Window) -> bool {
    window.is_fullscreen().unwrap_or(false)
}
