//! Lets the end-to-end tests operate the real window. macOS has no WebDriver
//! for WKWebView. Compiled only with `dev-harness`, which release builds refuse.
//!
//! A test writes `drive/in.js` in the data folder and reads `drive/out.json`.
//! A first line of `//size W H` resizes the window, and a file starting with
//! `//shot` saves `drive/shot.png` instead. `//terminate` acts like Cmd+Q.
//! `//drop` acts as if the files, folders and web addresses named on the
//! following lines were dropped onto the window. A first of them such as
//! `@120,300` says where, in CSS pixels.
//!
//! `//window float` as the very first line picks another window than the main
//! one. `//pointer 20 10` acts as if the pointer were there in the floating
//! control, and `//pointer` as if it had left. `//pointer lost` is the same
//! without a word from macOS.
//!
//! `//click 20 10` and `//key 46 option m` give the window the events of a real
//! mouse and keyboard, which a script in the page cannot imitate: WebKit
//! decides for itself what gets the keyboard. Nothing else on the Mac sees
//! them. Without a letter the modifiers alone go down, or up if there is none.

use crate::drops;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, DragDropEvent, LogicalSize, Manager, PhysicalPosition};

pub fn start(app: &AppHandle) {
    let Some(data) = std::env::var_os("MEETING_DESK_DATA_DIR") else {
        return;
    };
    let folder = PathBuf::from(data).join("drive");
    let app = app.clone();
    std::thread::spawn(move || serve(&app, &folder));
}

/// WebKit draws the page itself, so this works while the window is covered or
/// on another Space.
fn picture(window: &tauri::WebviewWindow, folder: PathBuf) {
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSImage};
    use objc2_foundation::{NSDictionary, NSError};

    let _ = window.with_webview(move |w| {
        let done = block2::RcBlock::new(move |image: *mut NSImage, _: *mut NSError| {
            // SAFETY: WebKit passes a valid image or null.
            let png = unsafe { image.as_ref() }
                .and_then(NSImage::TIFFRepresentation)
                .and_then(|tiff| NSBitmapImageRep::imageRepWithData(&tiff))
                .and_then(|rep| {
                    let options = NSDictionary::<_, AnyObject>::new();
                    // SAFETY: an empty dictionary has no values of a wrong type.
                    unsafe {
                        rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &options)
                    }
                });
            if let Some(png) = png {
                let partial = folder.join("shot.tmp");
                if std::fs::write(&partial, png.to_vec()).is_ok() {
                    let _ = std::fs::rename(&partial, folder.join("shot.png"));
                }
            }
        });
        // SAFETY: the live WKWebView, on the main thread.
        unsafe {
            let view = &*w.inner().cast::<objc2_web_kit::WKWebView>();
            view.takeSnapshotWithConfiguration_completionHandler(None, &done);
        }
    });
}

fn real_event(window: &tauri::WebviewWindow, line: String) {
    use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType, NSWindow};
    use objc2_foundation::{NSPoint, NSString};

    let target = window.clone();
    let _ = window.run_on_main_thread(move || {
        let Ok(native) = target.ns_window() else {
            return;
        };
        // SAFETY: Tauri's live window, on the main thread.
        let native = unsafe { &*native.cast::<NSWindow>() };
        let number = native.windowNumber();
        let time = objc2_foundation::NSProcessInfo::processInfo().systemUptime();
        if let Some(at) = line.strip_prefix("//click ") {
            let at: Vec<f64> = at.split(' ').filter_map(|n| n.trim().parse().ok()).collect();
            let [x, y] = at[..] else { return };
            let Some(content) = native.contentView() else {
                return;
            };
            let at = NSPoint::new(x, content.frame().size.height - y);
            // To the page itself: a window that is behind ignores the first click.
            let Some(view) = content.hitTest(at) else {
                return;
            };
            native.makeFirstResponder(Some(&view));
            for kind in [NSEventType::LeftMouseDown, NSEventType::LeftMouseUp] {
                let event = NSEvent::mouseEventWithType_location_modifierFlags_timestamp_windowNumber_context_eventNumber_clickCount_pressure(
                    kind, at, NSEventModifierFlags::empty(), time, number, None, 0, 1, 1.0,
                );
                match event {
                    Some(event) if kind == NSEventType::LeftMouseDown => view.mouseDown(&event),
                    Some(event) => view.mouseUp(&event),
                    None => {}
                }
            }
            return;
        }
        let mut words = line.trim_start_matches("//key ").split_whitespace();
        let Some(code) = words.next().and_then(|n| n.parse::<u16>().ok()) else {
            return;
        };
        let mut flags = NSEventModifierFlags::empty();
        let mut letter = None;
        for word in words {
            match word {
                "option" => flags |= NSEventModifierFlags::Option,
                "control" => flags |= NSEventModifierFlags::Control,
                "shift" => flags |= NSEventModifierFlags::Shift,
                "command" => flags |= NSEventModifierFlags::Command,
                other => letter = Some(NSString::from_str(other)),
            }
        }
        let kinds: &[NSEventType] = match letter {
            Some(_) => &[NSEventType::KeyDown, NSEventType::KeyUp],
            None => &[NSEventType::FlagsChanged],
        };
        let letter = letter.unwrap_or_default();
        for kind in kinds {
            let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
                *kind, NSPoint::new(0.0, 0.0), flags, time, number, None, &letter, &letter, false, code,
            );
            if let Some(event) = event {
                native.sendEvent(&event);
            }
        }
    });
}

/// The same events macOS sends for a real drag.
fn drop_things(app: &AppHandle, lines: &str) {
    let mut lines = lines.lines().filter(|l| !l.is_empty()).peekable();
    let place = lines
        .next_if(|l| l.starts_with('@'))
        .and_then(|l| l[1..].split_once(','))
        .and_then(|(x, y)| Some((x.trim().parse().ok()?, y.trim().parse().ok()?)));
    let (x, y) = place.unwrap_or_default();
    let position = PhysicalPosition::new(x, y);
    let mut link = None;
    let mut paths: Vec<PathBuf> = vec![];
    for line in lines {
        match drops::web_link(line, None) {
            Some(found) => link = Some(found),
            None => paths.push(line.into()),
        }
    }
    if !paths.is_empty() {
        let paths = paths.clone();
        drops::handle(app, "main", &DragDropEvent::Enter { paths, position });
    }
    drops::dropped(app, "main", paths, link, position);
}

fn serve(app: &AppHandle, folder: &Path) {
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let input = folder.join("in.js");
        let Ok(script) = std::fs::read_to_string(&input) else {
            continue;
        };
        let _ = std::fs::remove_file(&input);
        let (label, script) = match script.strip_prefix("//window ") {
            Some(rest) => rest.split_once('\n').unwrap_or((rest, "")),
            None => ("main", script.as_str()),
        };
        let script = script.to_owned();
        if let Some(at) = script.strip_prefix("//pointer") {
            let mut at = at.split_whitespace().filter_map(|n| n.parse().ok());
            let at = at.next().zip(at.next());
            crate::float::pretend(at);
            // The report of macOS is what gets lost.
            if script != "//pointer lost" {
                let app = app.state::<crate::state::App>();
                app.float.send(crate::float::Msg::Pointer(at));
            }
            continue;
        }
        let Some(window) = app.get_webview_window(label) else {
            continue;
        };
        if script.starts_with("//shot") {
            picture(&window, folder.to_owned());
            continue;
        }
        if script.starts_with("//click ") || script.starts_with("//key ") {
            real_event(&window, script);
            continue;
        }
        if script.starts_with("//terminate") {
            let _ = app.run_on_main_thread(crate::platform::terminate);
            continue;
        }
        if let Some(lines) = script.strip_prefix("//drop") {
            drop_things(app, lines);
            continue;
        }
        let size = script
            .lines()
            .next()
            .and_then(|l| l.strip_prefix("//size "));
        if let Some((w, h)) = size.and_then(|s| s.split_once(' ')) {
            if let (Ok(w), Ok(h)) = (w.parse::<f64>(), h.parse::<f64>()) {
                let _ = window.set_size(LogicalSize::new(w, h));
            }
        }
        let folder = folder.to_owned();
        let _ = window.eval_with_callback(script, move |result| {
            let partial = folder.join("out.tmp");
            if std::fs::write(&partial, result).is_ok() {
                let _ = std::fs::rename(&partial, folder.join("out.json"));
            }
        });
    }
}
