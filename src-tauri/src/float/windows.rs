//! The small Notetaker and Quick Notes windows. They take the keyboard without
//! bringing the main window along. Quick Notes stays above other apps, the
//! Notetaker only if a person pinned it.

use super::panel;
use crate::state::App;
use crate::tray;
use std::collections::HashMap;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;
use tauri::{
    AppHandle, Emitter, LogicalSize, Manager, TitleBarStyle, Url, WebviewUrl, WebviewWindow,
    WebviewWindowBuilder,
};

pub const NOTETAKER: &str = "notetaker";
pub const QUICK_NOTES: &str = "quick-notes";
/// The card with a new version of a selected text.
pub const REWRITE: &str = "rewrite";
pub const REWRITE_SIZE: (f64, f64) = (440.0, 360.0);
/// The page of a closed window is kept this long, so that it opens again at
/// once and has time to save.
#[cfg(not(feature = "dev-harness"))]
const KEPT: Duration = Duration::from_secs(300);
#[cfg(feature = "dev-harness")]
const KEPT: Duration = Duration::from_secs(4);
const RELEASE: Duration = Duration::from_secs(2);

const NORMAL: (f64, f64) = (500.0, 420.0);
const LARGE: (f64, f64) = (900.0, 700.0);

/// Shared by all windows.
#[derive(Default)]
pub struct Windows {
    /// Which window may write a document.
    writers: Mutex<HashMap<String, String>>,
    released: Condvar,
    /// The note to show next in Quick Notes.
    wanted: Mutex<Option<String>>,
    /// How often each window was opened, so that an old timer leaves one that
    /// was opened again.
    opened: Mutex<HashMap<String, u32>>,
    /// Windows whose page has ended, with its address.
    asleep: Mutex<HashMap<String, Url>>,
}

impl Windows {
    /// Makes `window` the one that may write. The one before saves first; it
    /// has two seconds. Blocks meanwhile.
    pub fn claim(&self, app: &AppHandle, key: &str, window: &str) {
        let mut writers = self.writers.lock().unwrap_or_else(PoisonError::into_inner);
        let other = |w: &HashMap<String, String>| w.get(key).is_some_and(|w| w != window);
        if other(&writers) {
            let claimed = serde_json::json!({ "key": key, "window": window });
            let _ = app.emit("notes-claimed", claimed);
            (writers, _) = self
                .released
                .wait_timeout_while(writers, RELEASE, |w| other(w))
                .unwrap_or_else(PoisonError::into_inner);
        }
        writers.insert(key.to_owned(), window.to_owned());
    }

    pub fn release(&self, key: &str, window: &str) {
        self.release_if(|k, w| k == key && w == window);
    }

    fn release_if(&self, gone: impl Fn(&str, &str) -> bool) {
        let mut writers = self.writers.lock().unwrap_or_else(PoisonError::into_inner);
        writers.retain(|key, window| !gone(key, window));
        self.released.notify_all();
    }

    pub fn want(&self, note: Option<String>) {
        *self.wanted.lock().unwrap_or_else(PoisonError::into_inner) = note;
    }

    /// Once: the note a person asked for.
    pub fn take_wanted(&self) -> Option<String> {
        self.wanted
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    fn count(&self, label: &str) -> u32 {
        let mut opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        let count = opened.entry(label.to_owned()).or_default();
        *count += 1;
        *count
    }

    fn sleep(&self, label: &str, page: Url) {
        let mut asleep = self.asleep.lock().unwrap_or_else(PoisonError::into_inner);
        asleep.insert(label.to_owned(), page);
    }

    fn wake(&self, label: &str) -> Option<Url> {
        let mut asleep = self.asleep.lock().unwrap_or_else(PoisonError::into_inner);
        asleep.remove(label)
    }

    fn opened(&self, label: &str) -> u32 {
        let opened = self.opened.lock().unwrap_or_else(PoisonError::into_inner);
        opened.get(label).copied().unwrap_or_default()
    }
}

/// On the main thread. A window that is there already comes back as it was,
/// in front of whatever covered it. Nothing here hides or closes one.
pub fn open(app: &AppHandle, label: &'static str) {
    app.state::<Windows>().count(label);
    let window = match app.get_webview_window(label) {
        Some(window) => {
            if let Some(page) = app.state::<Windows>().wake(label) {
                let _ = window.navigate(page);
            }
            window
        }
        None => match create(app, label) {
            Ok(window) => window,
            Err(e) => return log::warn!("a small window could not open: {e}"),
        },
    };
    panel::show(&window);
    let _ = app.emit_to(label, "window-opened", ());
}

fn create(app: &AppHandle, label: &str) -> tauri::Result<WebviewWindow> {
    let (page, title, size, least) = if label == NOTETAKER {
        (
            "notetaker.html",
            "Notetaker",
            (420.0, 560.0),
            (360.0, 420.0),
        )
    } else if label == REWRITE {
        ("rewrite.html", "Improve Text", REWRITE_SIZE, (360.0, 280.0))
    } else {
        ("quick-notes.html", "Quick Notes", NORMAL, (400.0, 320.0))
    };
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title(title)
        .inner_size(size.0, size.1)
        .min_inner_size(least.0, least.1)
        .title_bar_style(TitleBarStyle::Overlay)
        .hidden_title(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(false)
        .center()
        .build()?;
    panel::become_note_panel(&window, label != NOTETAKER || notetaker_on_top(app));
    Ok(window)
}

fn notetaker_on_top(app: &AppHandle) -> bool {
    let settings = app.state::<App>().engine.store.settings();
    settings.is_ok_and(|s| s.floating.notetaker_on_top)
}

/// On the main thread. The Notetaker above the windows of every app, or among them.
pub fn keep_notetaker_on_top(app: &AppHandle, on_top: bool) {
    if let Some(window) = app.get_webview_window(NOTETAKER) {
        panel::keep_on_top(&window, on_top);
    }
}

/// Hides it now and ends its page later, which frees its memory. The window
/// itself stays: macOS raises an error when a window that was made a panel is
/// destroyed, and that ended the whole app.
pub fn close(window: &WebviewWindow) {
    let (app, label) = (window.app_handle().clone(), window.label().to_owned());
    let _ = window.hide();
    let _ = app.emit_to(&label, "window-closed", ());
    let opened = app.state::<Windows>().opened(&label);
    std::thread::spawn(move || {
        std::thread::sleep(KEPT);
        let windows = app.state::<Windows>();
        if windows.opened(&label) != opened {
            return;
        }
        if let Some(window) = app.get_webview_window(&label) {
            let page = window.url();
            if let (Ok(page), Ok(blank)) = (page, Url::parse("about:blank")) {
                if page != blank && window.navigate(blank).is_ok() {
                    windows.sleep(&label, page);
                }
            }
        }
        windows.release_if(|_, window| window == label);
    });
}

pub fn resize_quick_notes(window: &WebviewWindow, large: bool) -> tauri::Result<()> {
    let (w, h) = if large { LARGE } else { NORMAL };
    window.set_size(LogicalSize::new(w, h))
}

pub fn open_main(app: &AppHandle, route: Option<&str>) {
    let (handle, route) = (app.clone(), route.map(str::to_owned));
    let _ = app.run_on_main_thread(move || {
        tray::show_window(&handle);
        if let Some(route) = route {
            let _ = handle.emit_to("main", "navigate", route);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_document_is_released_only_by_its_writer() {
        let windows = Windows::default();
        let writer = |key: &str| windows.writers.lock().unwrap().get(key).cloned();
        let set = |key: &str, window: &str| {
            let mut writers = windows.writers.lock().unwrap();
            writers.insert(key.into(), window.into());
        };
        set("a", "main");
        set("b", NOTETAKER);
        windows.release("a", NOTETAKER);
        assert_eq!(writer("a").as_deref(), Some("main"));
        windows.release("a", "main");
        assert_eq!(writer("a"), None);
        windows.release_if(|_, window| window == NOTETAKER);
        assert_eq!(writer("b"), None);
    }

    #[test]
    fn a_wanted_note_is_opened_once() {
        let windows = Windows::default();
        windows.want(Some("n".into()));
        assert_eq!(windows.take_wanted().as_deref(), Some("n"));
        assert_eq!(windows.take_wanted(), None);
    }
}
