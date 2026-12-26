//! Spelling and grammar of a text: of a selection on its card, and of what a
//! person types in another app, if they turned that on. See docs/writing.md.

pub mod field;
pub mod found;
mod marks;
pub mod plan;
pub mod spell;
mod watch;

use tauri::AppHandle;

/// On the main thread, once. Nothing runs until a person turns the check on.
pub fn start(app: &AppHandle) {
    watch::start(app);
}

/// The settings may have turned the check of typing on or off, or a word is
/// known now.
pub fn settings_changed(_app: &AppHandle) {
    watch::tell(watch::Msg::Settings);
}
