//! Lets the end-to-end tests operate the real window. macOS has no WebDriver
//! for WKWebView. Compiled only with `dev-harness`, which release builds refuse.
//!
//! A test writes `drive/in.js` in the data folder and reads `drive/out.json`.
//! A first line of `//size W H` resizes the window, and a file starting with
//! `//shot` saves `drive/shot.png` instead. `//terminate` acts like Cmd+Q.
//! `//drop` acts as if the files and folders named on the following lines were
//! dropped onto the window.

use crate::drops;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, DragDropEvent, LogicalSize, Manager};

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

/// The same events macOS sends for a real drag.
fn drop_files(app: &AppHandle, paths: impl Iterator<Item = PathBuf>) {
    let paths: Vec<_> = paths.collect();
    let position = tauri::PhysicalPosition::new(0.0, 0.0);
    let enter = DragDropEvent::Enter {
        paths: paths.clone(),
        position,
    };
    drops::handle(app, &enter);
    drops::handle(app, &DragDropEvent::Drop { paths, position });
}

fn serve(app: &AppHandle, folder: &Path) {
    loop {
        std::thread::sleep(Duration::from_millis(50));
        let input = folder.join("in.js");
        let Ok(script) = std::fs::read_to_string(&input) else {
            continue;
        };
        let _ = std::fs::remove_file(&input);
        let Some(window) = app.get_webview_window("main") else {
            continue;
        };
        if script.starts_with("//shot") {
            picture(&window, folder.to_owned());
            continue;
        }
        if script.starts_with("//terminate") {
            let _ = app.run_on_main_thread(crate::platform::terminate);
            continue;
        }
        if let Some(paths) = script.strip_prefix("//drop") {
            drop_files(app, paths.lines().filter(|l| !l.is_empty()).map(Into::into));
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
