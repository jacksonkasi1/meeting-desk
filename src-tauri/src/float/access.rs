//! macOS's Accessibility permission, and the few of its functions used here.
//! Only the role of a field is ever read, never what is in it.

use objc2_foundation::{NSDictionary, NSNumber, NSString};
use std::ffi::c_void;

type Ref = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementSetMessagingTimeout(element: Ref, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(element: Ref, name: Ref, out: *mut Ref) -> i32;
    fn AXUIElementIsAttributeSettable(element: Ref, name: Ref, out: *mut u8) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    fn CFGetTypeID(value: Ref) -> usize;
    fn CFStringGetTypeID() -> usize;
}

pub fn allowed() -> bool {
    // A test must never type into the apps of the person at this Mac.
    if cfg!(feature = "dev-harness") {
        return false;
    }
    // SAFETY: no arguments.
    unsafe { AXIsProcessTrusted() }
}

/// Removes our own entry from the list. After an update it is still there and
/// switched on, but belongs to the version before: without a Developer ID macOS
/// knows an app by its exact build. While it is there, macOS neither allows
/// typing nor asks again.
pub fn forget(identifier: &str) {
    if cfg!(feature = "dev-harness") || allowed() {
        return;
    }
    let done = std::process::Command::new("/usr/bin/tccutil")
        .args(["reset", "Accessibility", identifier])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    if !done.is_ok_and(|status| status.success()) {
        log::warn!("the old Accessibility entry could not be removed");
    }
}

/// macOS shows its own question, with a button to System Settings.
pub fn request() {
    let key = NSString::from_str("AXTrustedCheckOptionPrompt");
    let options = NSDictionary::from_slices(&[&*key], &[&*NSNumber::new_bool(true)]);
    // SAFETY: NSDictionary is CFDictionary; the call only reads it.
    unsafe { AXIsProcessTrustedWithOptions((&raw const *options).cast()) };
}

struct Element(Ref);

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: each came from a "Create" or "Copy" function.
        unsafe { CFRelease(self.0) };
    }
}

impl Element {
    fn get(&self, name: &str) -> Option<Element> {
        let name = NSString::from_str(name);
        let mut out: Ref = std::ptr::null();
        // SAFETY: a live element, NSString is CFString, and a valid place for
        // the result, which is ours to release.
        let status =
            unsafe { AXUIElementCopyAttributeValue(self.0, (&raw const *name).cast(), &mut out) };
        (status == 0 && !out.is_null()).then(|| Element(out))
    }

    fn text(&self, name: &str) -> Option<String> {
        let value = self.get(name)?;
        // SAFETY: the type is checked before the value is taken for a string.
        unsafe {
            (CFGetTypeID(value.0) == CFStringGetTypeID())
                .then(|| (*value.0.cast::<NSString>()).to_string())
        }
    }

    fn can_set(&self, name: &str) -> bool {
        let name = NSString::from_str(name);
        let mut out = 0;
        // SAFETY: as in `get`.
        let status =
            unsafe { AXUIElementIsAttributeSettable(self.0, (&raw const *name).cast(), &mut out) };
        status == 0 && out != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Text,
    Password,
    /// Certainly nothing that takes text, such as a button.
    Other,
    /// The app does not say. Many that draw their own text do not.
    Unknown,
}

/// What has the cursor in this app. Asking also makes Chrome and apps built on
/// it start to answer, so the first answer can be `Unknown`.
pub fn field(pid: i32) -> Field {
    // SAFETY: any process id is accepted; the result is ours to release.
    let app = unsafe { AXUIElementCreateApplication(pid) };
    if app.is_null() {
        return Field::Unknown;
    }
    let app = Element(app);
    // SAFETY: a live element. An app that hangs must not hold us up.
    unsafe { AXUIElementSetMessagingTimeout(app.0, 0.1) };
    let Some(focused) = app.get("AXFocusedUIElement") else {
        return Field::Unknown;
    };
    kind(
        focused.text("AXRole").as_deref(),
        focused.text("AXSubrole").as_deref(),
        || focused.can_set("AXSelectedTextRange"),
    )
}

fn kind(role: Option<&str>, subrole: Option<&str>, takes_text: impl FnOnce() -> bool) -> Field {
    if subrole == Some("AXSecureTextField") {
        return Field::Password;
    }
    match role {
        Some("AXTextField" | "AXTextArea" | "AXComboBox" | "AXSearchField") => Field::Text,
        Some(
            "AXButton" | "AXCheckBox" | "AXRadioButton" | "AXMenuItem" | "AXMenuButton"
            | "AXPopUpButton" | "AXImage" | "AXStaticText" | "AXTable" | "AXOutline" | "AXList"
            | "AXRow" | "AXCell" | "AXScrollArea" | "AXToolbar" | "AXSlider" | "AXLink"
            | "AXWebArea" | "AXTabGroup" | "AXHeading",
        ) => {
            if takes_text() {
                Field::Text
            } else {
                Field::Other
            }
        }
        _ => Field::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_judged_by_its_role_alone() {
        let no = || false;
        assert_eq!(kind(Some("AXTextArea"), None, no), Field::Text);
        let password = Some("AXSecureTextField");
        assert_eq!(kind(Some("AXTextField"), password, no), Field::Password);
        assert_eq!(kind(Some("AXButton"), None, no), Field::Other);
        assert_eq!(kind(Some("AXWebArea"), None, no), Field::Other);
        // A page that can be written in, such as a mail.
        assert_eq!(kind(Some("AXWebArea"), None, || true), Field::Text);
        assert_eq!(kind(Some("AXGroup"), None, no), Field::Unknown);
        assert_eq!(kind(None, None, no), Field::Unknown);
    }
}
