//! The floating control, dictation and the small windows.

use super::blocking;
use crate::float::{self, windows, Action, Msg};
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager, State, WebviewWindow};

fn refused(_: tauri::Error) -> AppError {
    AppError::internal("macOS did not allow this. Try again.")
}

// The control's own page

#[tauri::command]
pub fn float_ready(app: State<App>) -> FloatStatus {
    app.float.status()
}

#[tauri::command]
pub fn float_settled(app: State<App>, form: FloatForm) {
    app.float.send(Msg::Settled(form));
}

#[tauri::command]
pub fn float_height(app: State<App>, height: f64) {
    app.float.send(Msg::Height(height));
}

#[tauri::command]
pub fn float_press(app: State<App>, action: FloatAction) {
    app.float.send(Msg::Press(action));
}

#[tauri::command]
pub fn float_menu(app: AppHandle, action: Option<FloatAction>) -> Result<()> {
    float::menu(&app, action).map_err(refused)
}

#[tauri::command]
pub fn float_drag(app: State<App>) {
    app.float.send(Msg::Drag);
}

#[tauri::command]
pub fn float_learn(app: State<App>, answer: LearnAnswer) {
    app.float.send(Msg::Learn(answer));
}

// Dictation, also in our own windows

#[tauri::command]
pub fn dictate_here(app: State<App>, window: WebviewWindow) {
    app.float.press_here(window.label());
}

#[tauri::command]
pub fn dictation_field(app: State<App>, window: WebviewWindow, has: bool) {
    app.float.set_field(window.label(), has);
}

#[tauri::command]
pub fn dictation_cancel(app: State<App>) {
    app.float.control(Action::Cancel);
}

/// Esc in one of our own windows: not typed, but not lost.
#[tauri::command]
pub fn dictation_escape(app: State<App>) {
    app.float.control(Action::Escape);
}

#[tauri::command]
pub fn dictation_keep(app: State<App>) {
    app.float.control(Action::Keep);
}

#[tauri::command]
pub fn dictation_dismiss(app: State<App>) {
    app.float.control(Action::Dismiss);
}

#[tauri::command]
pub fn dictation_copy(app: State<App>) {
    app.float.control(Action::Copy);
}

#[tauri::command]
pub fn dictation_paste(app: State<App>) {
    app.float.control(Action::Paste);
}

#[tauri::command]
pub async fn dictation_help(app: AppHandle, help: DictationHelp) -> Result<()> {
    blocking(move || {
        app.state::<App>().float.control(Action::Dismiss);
        float::help(&app, help)
    })
    .await
}

// Settings

#[tauri::command]
pub async fn shortcuts(app: AppHandle) -> Result<Vec<ShortcutInfo>> {
    blocking(move || Ok(app.state::<App>().float.shortcuts())).await
}

/// Kept even when it does not work, so that a person sees why.
#[tauri::command]
pub async fn set_shortcut(
    app: AppHandle,
    action: FloatAction,
    shortcut: Option<Shortcut>,
) -> Result<ShortcutInfo> {
    blocking(move || {
        float::change(&app, |f| {
            let place = match action {
                FloatAction::Dictate => &mut f.dictate,
                FloatAction::Notetaker => &mut f.notetaker,
                FloatAction::QuickNotes => &mut f.quick_notes,
                FloatAction::PasteLast => &mut f.paste_last,
                FloatAction::Rewrite => &mut f.rewrite,
                FloatAction::Improve => &mut f.improve,
            };
            *place = shortcut.clone();
        })?;
        app.state::<App>()
            .float
            .shortcuts()
            .into_iter()
            .find(|s| s.action == action)
            .ok_or_else(|| AppError::internal("The shortcut could not be checked."))
    })
    .await
}

#[tauri::command]
pub fn pause_shortcuts(app: State<App>, paused: bool) {
    app.float.send(Msg::Pause(paused));
}

#[tauri::command]
pub async fn accessibility(app: AppHandle) -> Result<AccessibilityState> {
    blocking(move || float::accessibility(&app)).await
}

#[tauri::command]
pub async fn request_accessibility(app: AppHandle) -> Result<()> {
    blocking(move || {
        float::request_accessibility(&app);
        Ok(())
    })
    .await
}

// Windows

#[tauri::command]
pub fn open_main(app: AppHandle, route: Option<String>) {
    windows::open_main(&app, route.as_deref());
}

#[tauri::command]
pub fn open_notetaker(app: AppHandle) {
    windows::open(&app, windows::NOTETAKER);
}

/// Remembered, and done at once to the window that is open.
#[tauri::command]
pub async fn keep_notetaker_on_top(app: AppHandle, on: bool) -> Result<()> {
    blocking(move || {
        float::change(&app, |f| f.notetaker_on_top = on)?;
        float::on_main(&app, move |app| windows::keep_notetaker_on_top(app, on));
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn open_quick_notes(app: AppHandle, id: Option<String>) {
    app.state::<windows::Windows>().want(id);
    windows::open(&app, windows::QUICK_NOTES);
}

/// The note asked for by `open_quick_notes`, once.
#[tauri::command]
pub fn wanted_quick_note(windows: State<windows::Windows>) -> Option<String> {
    windows.take_wanted()
}

#[tauri::command]
pub fn resize_quick_notes(window: WebviewWindow, large: bool) -> Result<()> {
    windows::resize_quick_notes(&window, large).map_err(refused)
}

#[tauri::command]
pub fn close_window(window: WebviewWindow) {
    windows::close(&window);
}

#[tauri::command]
pub async fn claim_notes(app: AppHandle, window: WebviewWindow, key: String) -> Result<()> {
    blocking(move || {
        app.state::<windows::Windows>()
            .claim(&app, &key, window.label());
        Ok(())
    })
    .await
}

#[tauri::command]
pub fn release_notes(app: AppHandle, window: WebviewWindow, key: String) {
    app.state::<windows::Windows>()
        .release(&key, window.label());
    let _ = app.emit("notes-released", key);
}
