//! The menu bar item, window visibility and quitting.

use crate::state::App;
use md_types::{RecordingPhase, RecordingStatus};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Emitter, Manager, Wry};
use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};

struct Tray {
    icon: TrayIcon,
    status: MenuItem<Wry>,
    pause: MenuItem<Wry>,
    stop: MenuItem<Wry>,
    last: std::sync::Mutex<Option<(i64, RecordingPhase)>>,
    quit_question: Question,
}

/// A question that is on the screen at most once.
#[derive(Default)]
struct Question(AtomicBool);

impl Question {
    /// False while it is still being asked.
    fn ask(&self) -> bool {
        !self.0.swap(true, Ordering::AcqRel)
    }

    fn answered(&self) {
        self.0.store(false, Ordering::Release);
    }
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let status = MenuItem::with_id(app, "status", "Not recording", false, None::<&str>)?;
    let open = MenuItem::with_id(app, "open", "Open Meeting Desk", true, None::<&str>)?;
    let record = MenuItem::with_id(app, "record", "Start Recording…", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, "pause", "Pause", false, None::<&str>)?;
    let stop = MenuItem::with_id(app, "stop", "Stop Recording", false, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Meeting Desk", true, None::<&str>)?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(
        app,
        &[
            &status,
            &pause,
            &stop,
            &line()?,
            &open,
            &record,
            &line()?,
            &quit,
        ],
    )?;
    let icon = TrayIconBuilder::with_id("main")
        .icon_templated(tauri::include_image!("icons/tray.png"))
        .tooltip("Meeting Desk")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => show_window(app),
            "record" => {
                show_window(app);
                let _ = app.emit_to("main", "navigate", "record");
            }
            "pause" => toggle_pause(app),
            "stop" => self::stop(app),
            "quit" => request_quit(app),
            _ => {}
        })
        .build(app)?;
    app.manage(Tray {
        icon,
        status,
        pause,
        stop,
        last: std::sync::Mutex::default(),
        quit_question: Question::default(),
    });
    Ok(())
}

/// Called several times a second; touches the menu only when it changes.
pub fn update(app: &AppHandle, recording: Option<&RecordingStatus>) {
    let Some(tray) = app.try_state::<Tray>() else {
        return;
    };
    let now = recording.map(|r| (r.elapsed_ms / 1000, r.phase));
    let mut last = tray
        .last
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if *last == now {
        return;
    }
    *last = now;
    drop(last);
    let handle = app.clone();
    // Menu calls from another thread would wait for the main one, which may
    // itself be waiting for the recording to stop.
    let _ = app.run_on_main_thread(move || show(&handle, now));
}

fn show(app: &AppHandle, now: Option<(i64, RecordingPhase)>) {
    let Some(tray) = app.try_state::<Tray>() else {
        return;
    };
    let active = now.is_some_and(|(_, p)| p != RecordingPhase::Stopping);
    let paused = now.is_some_and(|(_, p)| p == RecordingPhase::Paused);
    let text = now.map(|(s, _)| {
        let time = if s >= 3600 {
            format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
        } else {
            format!("{:02}:{:02}", s / 60, s % 60)
        };
        if paused {
            format!("Paused {time}")
        } else {
            format!("● {time}")
        }
    });
    let _ = tray.icon.set_title(text.as_deref());
    let _ = tray.status.set_text(match (&text, paused) {
        (None, _) => "Not recording",
        (_, true) => "Recording paused",
        _ => "Recording",
    });
    let _ = tray.pause.set_text(if paused { "Resume" } else { "Pause" });
    let _ = tray.pause.set_enabled(active);
    let _ = tray.stop.set_enabled(active);
}

pub fn show_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

fn toggle_pause(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        let engine = &app.state::<App>().engine;
        let paused = engine
            .recording_status()
            .is_some_and(|s| s.phase == RecordingPhase::Paused);
        let result = if paused {
            engine.resume_recording()
        } else {
            engine.pause_recording()
        };
        if let Err(e) = result {
            let _ = app.emit("notice", e);
        }
    });
}

fn stop(app: &AppHandle) {
    let app = app.clone();
    std::thread::spawn(move || {
        if let Err(e) = app.state::<App>().engine.stop_recording() {
            let _ = app.emit("notice", e);
        }
    });
}

/// Whether quitting now would end or lose a recording.
pub fn must_confirm_quit(app: &AppHandle) -> bool {
    let engine = &app.state::<App>().engine;
    engine.is_recording() || engine.quitting_loses_audio()
}

/// Quits after confirming if a recording would end or be lost.
pub fn request_quit(app: &AppHandle) {
    let engine = &app.state::<App>().engine;
    let (title, message, quit, stay) = if engine.quitting_loses_audio() {
        (
            "Quit and lose a recording?",
            "A recording has not been transcribed yet, and your settings do not allow it to be recovered later. If you quit now, it is lost for good.",
            "Quit and Lose It",
            "Keep Open",
        )
    } else if engine.is_recording() {
        (
            "Stop recording and quit?",
            "The recording will be stopped and saved. It will be transcribed the next time you open Meeting Desk.",
            "Stop and Quit",
            "Keep Recording",
        )
    } else {
        app.exit(0);
        return;
    };
    show_window(app);
    // Quitting again while it is open would put a second one on top.
    let tray = app.try_state::<Tray>();
    if tray.is_some_and(|tray| !tray.quit_question.ask()) {
        return;
    }
    let handle = app.clone();
    app.dialog()
        .message(message)
        .title(title)
        .kind(MessageDialogKind::Warning)
        .buttons(MessageDialogButtons::OkCancelCustom(
            quit.into(),
            stay.into(),
        ))
        .show(move |confirmed| {
            if let Some(tray) = handle.try_state::<Tray>() {
                tray.quit_question.answered();
            }
            if confirmed {
                handle.exit(0);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_asked_once_until_it_is_answered() {
        let question = Question::default();
        assert!(question.ask());
        assert!(!question.ask(), "it is still on the screen");
        question.answered();
        assert!(question.ask());
    }
}
