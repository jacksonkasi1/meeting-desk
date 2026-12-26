//! The few macOS services Tauri does not cover.

use crate::links::WebLink;
use crate::tray;
use md_types::{AppError, Result};
use objc2::ffi::class_addMethod;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Imp, NSObjectProtocol, ProtocolObject, Sel};
use objc2::{class, msg_send, sel};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;
use tauri::AppHandle;

pub fn disable_core_dumps() {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: a valid pointer to an initialised struct.
    if unsafe { libc::setrlimit(libc::RLIMIT_CORE, &none) } != 0 {
        log::warn!("core dumps could not be disabled");
    }
}

/// Prevents idle sleep and App Nap until dropped.
pub struct StayAwake(Retained<ProtocolObject<dyn NSObjectProtocol>>);

// SAFETY: the token is only passed back to NSProcessInfo, which is thread-safe.
unsafe impl Send for StayAwake {}

impl StayAwake {
    pub fn new() -> Self {
        let options = NSActivityOptions::UserInitiated | NSActivityOptions::LatencyCritical;
        let reason = NSString::from_str("Recording a meeting");
        Self(NSProcessInfo::processInfo().beginActivityWithOptions_reason(options, &reason))
    }
}

impl Drop for StayAwake {
    fn drop(&mut self) {
        // SAFETY: the token came from beginActivityWithOptions and ends once.
        unsafe { NSProcessInfo::processInfo().endActivity(&self.0) };
    }
}

/// Lets Cmd+Q, the Dock and logging out ask before they end a recording.
/// Without this, macOS ends the app without giving Tauri a say.
pub fn confirm_quit(app: &AppHandle) {
    static APP: OnceLock<AppHandle> = OnceLock::new();
    type Method = extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize;
    const CANCEL: usize = 0;
    const NOW: usize = 1;

    extern "C-unwind" fn should_terminate(_: *mut AnyObject, _: Sel, _: *mut AnyObject) -> usize {
        match APP.get() {
            Some(app) if tray::must_confirm_quit(app) => {
                tray::request_quit(app);
                CANCEL
            }
            _ => NOW,
        }
    }

    let _ = APP.set(app.clone());
    // SAFETY: called on the main thread. The delegate exists once Tauri runs
    // its setup, and the function matches the method's signature "Q@:@".
    let added = unsafe {
        let ns_app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let delegate: *mut AnyObject = msg_send![ns_app, delegate];
        delegate.as_ref().is_some_and(|delegate| {
            class_addMethod(
                std::ptr::from_ref(delegate.class()).cast_mut(),
                sel!(applicationShouldTerminate:),
                std::mem::transmute::<Method, Imp>(should_terminate),
                c"Q@:@".as_ptr(),
            )
            .as_bool()
        })
    };
    if !added {
        log::warn!("quitting from the Dock will not ask first");
    }
}

/// What Cmd+Q, the Dock and logging out do. For end-to-end tests.
#[cfg(feature = "dev-harness")]
pub fn terminate() {
    // SAFETY: called on the main thread; `terminate:` accepts nil.
    unsafe {
        let ns_app: *mut AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let nil: *mut AnyObject = std::ptr::null_mut();
        let _: () = msg_send![ns_app, terminate: nil];
    }
}

pub fn open_microphone_settings() -> Result<()> {
    open_privacy_settings("Privacy_Microphone")
}

/// macOS lists this under "Screen & System Audio Recording".
pub fn open_computer_sound_settings() -> Result<()> {
    open_privacy_settings("Privacy_ScreenCapture")
}

pub fn open_calendar_settings() -> Result<()> {
    open_privacy_settings("Privacy_Calendars")
}

fn open_privacy_settings(page: &str) -> Result<()> {
    Command::new("/usr/bin/open")
        .arg(format!(
            "x-apple.systempreferences:com.apple.preference.security?{page}"
        ))
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| ())
        .ok_or_else(|| AppError::internal("System Settings could not be opened."))
}

/// Selects the item in a Finder window. Nothing in it is opened.
pub fn reveal_in_finder(path: &Path) -> Result<()> {
    Command::new("/usr/bin/open")
        .arg("-R")
        .arg(path)
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| ())
        .ok_or_else(|| AppError::internal("Finder could not be opened."))
}

/// Opens a web page in the person's browser, or a new mail. `-u` keeps macOS from taking the
/// address for a file.
pub fn open_in_browser(link: &WebLink) -> Result<()> {
    Command::new("/usr/bin/open")
        .arg("-u")
        .arg(link.as_str())
        .status()
        .ok()
        .filter(|s| s.success())
        .map(|_| ())
        .ok_or_else(|| AppError::internal("The link could not be opened."))
}

/// The address or text a person is dragging from another app, with the title a
/// browser gives a link. Called on the main thread.
pub fn dragged_text() -> Option<(String, Option<String>)> {
    let name = NSString::from_str("Apple CFPasteboard drag");
    // SAFETY: the documented signature; the name is that of
    // NSPasteboardNameDrag.
    let board: Option<Retained<AnyObject>> =
        unsafe { msg_send![class!(NSPasteboard), pasteboardWithName: &*name] };
    text_on(&*board?)
}

fn text_on(board: &AnyObject) -> Option<(String, Option<String>)> {
    let string = |kind: &str| -> Option<String> {
        let kind = NSString::from_str(kind);
        // SAFETY: the documented signature of a pasteboard.
        let text: Option<Retained<NSString>> = unsafe { msg_send![board, stringForType: &*kind] };
        text.map(|t| t.to_string())
    };
    if let Some(address) = string("public.url") {
        return Some((address, string("public.url-name")));
    }
    Some((string("public.utf8-plain-text")?, None))
}

/// Explains why the app cannot open its data. True to try once more.
pub fn try_again(error: &AppError) -> bool {
    let action = error.action.as_deref().unwrap_or_default();
    // The message is an argument, never part of the script.
    let script = "on run argv\ndisplay alert \"Meeting Desk could not open\" message (item 1 of argv) as critical buttons {\"Quit\", \"Try Again\"} default button \"Try Again\"\nend run";
    Command::new("/usr/bin/osascript")
        .args(["-e", script, &format!("{}\n\n{action}", error.message)])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("Try Again"))
}

/// Before there is a window, a system dialog is the only way to explain.
pub fn show_startup_error(message: &str) {
    let text = format!("Meeting Desk could not start.\n\n{message}");
    // The message is an argument, never part of the script.
    let script =
        "on run argv\ndisplay alert \"Meeting Desk\" message (item 1 of argv) as critical\nend run";
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", script, &text])
        .status();
}

pub fn chip_name() -> String {
    Command::new("/usr/sbin/sysctl")
        .args(["-n", "machdep.cpu.brand_string"])
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map_or_else(|| "Mac".into(), |s| s.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dragged_link_is_read_with_its_title() {
        // Its own pasteboard, not one a person uses.
        let board: Retained<AnyObject> =
            unsafe { msg_send![class!(NSPasteboard), pasteboardWithUniqueName] };
        let put = |entries: &[(&str, &str)]| unsafe {
            let _: isize = msg_send![&board, clearContents];
            for (kind, text) in entries {
                let (kind, text) = (NSString::from_str(kind), NSString::from_str(text));
                let done: bool = msg_send![&board, setString: &*text, forType: &*kind];
                assert!(done);
            }
        };
        let text = ("public.utf8-plain-text", "words");
        assert_eq!(text_on(&board), None);
        put(&[text]);
        assert_eq!(text_on(&board), Some(("words".into(), None)));
        put(&[
            text,
            ("public.url", "https://a.example/"),
            ("public.url-name", "A page"),
        ]);
        assert_eq!(
            text_on(&board),
            Some(("https://a.example/".into(), Some("A page".into())))
        );
        unsafe {
            let _: () = msg_send![&board, releaseGlobally];
        }
    }
}
