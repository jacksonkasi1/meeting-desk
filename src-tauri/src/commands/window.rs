use crate::full_screen;
use tauri::Window;

/// Whether this window fills the screen now. Changes follow as an event.
#[tauri::command]
pub fn window_full_screen(window: Window) -> bool {
    full_screen::is_full(&window)
}
