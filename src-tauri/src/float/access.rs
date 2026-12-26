//! macOS's Accessibility permission, and the few of its functions used here.
//!
//! Of a field in another app, its role is read before anything is typed. What
//! is in it is read in three cases only, never from a password field, a terminal
//! or a password manager, and nothing of it is stored, logged or sent:
//!
//! - The selected text, at most 6000 characters, when a person presses the
//!   shortcut for changing it by voice, and once more right before it is
//!   replaced. See [`selected`].
//! - The one letter before the cursor, right before we type, to know whether
//!   the text needs a space. See [`letter_before`].
//! - The words we have just typed ourselves, for at most two minutes, to notice
//!   that a person corrects one of them. See [`Watched`] and `learn.rs`. Not if
//!   "Learn words I correct" is off. For this alone one thing is set in
//!   another app: see [`wake`].
//! - The text around the cursor while a person types, only if they turned on
//!   "Check spelling and grammar as I type". See `check/field.rs`.

use super::place::Rect;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSDictionary, NSNumber, NSString};
use std::ffi::c_void;
use zeroize::Zeroizing;

type Ref = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: Ref) -> bool;
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementSetMessagingTimeout(element: Ref, seconds: f32) -> i32;
    fn AXUIElementCopyAttributeValue(element: Ref, name: Ref, out: *mut Ref) -> i32;
    fn AXUIElementCopyParameterizedAttributeValue(
        element: Ref,
        name: Ref,
        of: Ref,
        out: *mut Ref,
    ) -> i32;
    fn AXValueCreate(kind: u32, value: *const c_void) -> Ref;
    fn AXValueGetValue(value: Ref, kind: u32, out: *mut c_void) -> bool;
    fn AXValueGetTypeID() -> usize;
    fn AXUIElementIsAttributeSettable(element: Ref, name: Ref, out: *mut u8) -> i32;
    fn AXUIElementSetAttributeValue(element: Ref, name: Ref, value: Ref) -> i32;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRelease(value: Ref);
    fn CFGetTypeID(value: Ref) -> usize;
    fn CFStringGetTypeID() -> usize;
    fn CFNumberGetTypeID() -> usize;
    fn CFEqual(a: Ref, b: Ref) -> bool;
}

/// CFRange, counted in UTF-16 units.
#[repr(C)]
#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Range {
    pub from: isize,
    pub length: isize,
}
const POINT: u32 = 1;
const SIZE: u32 = 2;
const RECT: u32 = 3;
const RANGE: u32 = 4;
/// An app that hangs must not hold us up.
const PATIENCE: f32 = 0.1;

pub fn allowed() -> bool {
    // A test must never type into the apps of the person at this Mac.
    if cfg!(feature = "dev-harness") && !is_test_window_in_front() {
        return false;
    }
    // SAFETY: no arguments.
    unsafe { AXIsProcessTrusted() }
}

/// The test's own window, by its process id. See `tests/e2e/typing.py`.
fn is_test_window_in_front() -> bool {
    let window = std::env::var("MEETING_DESK_TEST_WINDOW").ok();
    let front = NSWorkspace::sharedWorkspace().frontmostApplication();
    let front = front.map(|app| app.processIdentifier());
    window.is_some_and(|pid| pid.parse().ok() == front)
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

pub(super) struct Element(Ref);

// SAFETY: an accessibility element may be used from any thread; each call
// is a message to the other app.
unsafe impl Send for Element {}

impl Drop for Element {
    fn drop(&mut self) {
        // SAFETY: each came from a "Create" or "Copy" function.
        unsafe { CFRelease(self.0) };
    }
}

impl Element {
    pub(super) fn get(&self, name: &str) -> Option<Element> {
        let name = NSString::from_str(name);
        let mut out: Ref = std::ptr::null();
        // SAFETY: a live element, NSString is CFString, and a valid place for
        // the result, which is ours to release.
        let status =
            unsafe { AXUIElementCopyAttributeValue(self.0, (&raw const *name).cast(), &mut out) };
        (status == 0 && !out.is_null()).then(|| Element(out))
    }

    pub(super) fn text(&self, name: &str) -> Option<String> {
        self.get(name)?.as_text()
    }

    pub(super) fn number(&self, name: &str) -> Option<usize> {
        let value = self.get(name)?;
        // SAFETY: the type is checked before the value is taken for a number.
        let number = unsafe {
            (CFGetTypeID(value.0) == CFNumberGetTypeID())
                .then(|| (*value.0.cast::<NSNumber>()).as_i64())
        };
        usize::try_from(number?).ok()
    }

    pub(super) fn range(&self, name: &str) -> Option<Range> {
        let value = self.get(name)?;
        let mut range = Range::default();
        // SAFETY: the type is checked first, and the place fits a range, which
        // is the only kind that is accepted.
        let found = unsafe {
            CFGetTypeID(value.0) == AXValueGetTypeID()
                && AXValueGetValue(value.0, RANGE, (&raw mut range).cast())
        };
        found.then_some(range)
    }

    pub(super) fn text_in(&self, range: Range) -> Option<String> {
        let name = NSString::from_str("AXStringForRange");
        let mut out: Ref = std::ptr::null();
        // SAFETY: as in `get`; the range is copied by the call that wraps it.
        let status = unsafe {
            let of = AXValueCreate(RANGE, (&raw const range).cast());
            if of.is_null() {
                return None;
            }
            let of = Element(of);
            let name = (&raw const *name).cast();
            AXUIElementCopyParameterizedAttributeValue(self.0, name, of.0, &mut out)
        };
        let value = (status == 0 && !out.is_null()).then(|| Element(out))?;
        value.as_text()
    }

    fn as_text(&self) -> Option<String> {
        // SAFETY: the type is checked before the value is taken for a string.
        unsafe {
            (CFGetTypeID(self.0) == CFStringGetTypeID())
                .then(|| (*self.0.cast::<NSString>()).to_string())
        }
    }

    pub(super) fn can_set(&self, name: &str) -> bool {
        let name = NSString::from_str(name);
        let mut out = 0;
        // SAFETY: as in `get`.
        let status =
            unsafe { AXUIElementIsAttributeSettable(self.0, (&raw const *name).cast(), &mut out) };
        status == 0 && out != 0
    }
}

impl Element {
    /// The same thing in the other app.
    pub(super) fn is(&self, other: &Element) -> bool {
        // SAFETY: two live elements.
        unsafe { CFEqual(self.0, other.0) }
    }

    fn value<T: Default>(&self, value: &Element, kind: u32) -> Option<T> {
        let mut out = T::default();
        // SAFETY: the type is checked first, and every caller passes the kind
        // that belongs to `T`, so the place fits.
        let found = unsafe {
            CFGetTypeID(value.0) == AXValueGetTypeID()
                && AXValueGetValue(value.0, kind, (&raw mut out).cast())
        };
        found.then_some(out)
    }

    /// Where these letters are on the screen, counted from its upper left
    /// corner. Many apps do not say, or say something else.
    pub(super) fn bounds_of(&self, range: Range) -> Option<Rect> {
        let name = NSString::from_str("AXBoundsForRange");
        let mut out: Ref = std::ptr::null();
        // SAFETY: as in `text_in`.
        let status = unsafe {
            let of = AXValueCreate(RANGE, (&raw const range).cast());
            if of.is_null() {
                return None;
            }
            let of = Element(of);
            let name = (&raw const *name).cast();
            AXUIElementCopyParameterizedAttributeValue(self.0, name, of.0, &mut out)
        };
        let value = (status == 0 && !out.is_null()).then(|| Element(out))?;
        let [x, y, w, h] = self.value::<[f64; 4]>(&value, RECT)?;
        Some(Rect { x, y, w, h })
    }

    /// Where the whole field is, counted the same way.
    pub(super) fn frame(&self) -> Option<Rect> {
        let [x, y] = self.value::<[f64; 2]>(&self.get("AXPosition")?, POINT)?;
        let [w, h] = self.value::<[f64; 2]>(&self.get("AXSize")?, SIZE)?;
        Some(Rect { x, y, w, h })
    }

    /// Selects these letters, or puts the cursor there.
    pub(super) fn select(&self, range: Range) -> bool {
        let name = NSString::from_str("AXSelectedTextRange");
        // SAFETY: a live element, a CFString and a value that is released
        // after the call, which copies it.
        unsafe {
            let value = AXValueCreate(RANGE, (&raw const range).cast());
            if value.is_null() {
                return false;
            }
            let value = Element(value);
            AXUIElementSetAttributeValue(self.0, (&raw const *name).cast(), value.0) == 0
        }
    }

    /// Writes this in place of what is selected.
    pub(super) fn replace_selected(&self, text: &str) -> bool {
        let name = NSString::from_str("AXSelectedText");
        let text = NSString::from_str(text);
        // SAFETY: a live element and two CFStrings.
        unsafe {
            let (name, text) = ((&raw const *name).cast(), (&raw const *text).cast());
            AXUIElementSetAttributeValue(self.0, name, text) == 0
        }
    }
}

/// Where the selected text is on the screen, counted from its upper left
/// corner, if the app says so.
pub fn selected_bounds(pid: i32) -> Option<Rect> {
    let field = focused(pid).filter(|f| role(f) == Field::Text)?;
    let range = field
        .range("AXSelectedTextRange")
        .filter(|r| r.length > 0)?;
    field.bounds_of(range)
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
    focused(pid).map_or(Field::Unknown, |f| role(&f))
}

pub(super) fn focused(pid: i32) -> Option<Element> {
    // SAFETY: any process id is accepted; the result is ours to release.
    let app = unsafe { AXUIElementCreateApplication(pid) };
    if app.is_null() {
        return None;
    }
    let app = Element(app);
    // SAFETY: a live element.
    unsafe { AXUIElementSetMessagingTimeout(app.0, PATIENCE) };
    let focused = app.get("AXFocusedUIElement")?;
    // SAFETY: as above.
    unsafe { AXUIElementSetMessagingTimeout(focused.0, PATIENCE) };
    Some(focused)
}

pub(super) fn role(element: &Element) -> Field {
    kind(
        element.text("AXRole").as_deref(),
        element.text("AXSubrole").as_deref(),
        || element.can_set("AXSelectedTextRange"),
    )
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotSelected {
    Password,
    /// No text field, or the app does not say what is selected.
    Nothing,
    TooLong,
}

/// The selected text of the text field with the cursor, without a change.
pub fn selected(pid: i32, most: usize) -> Result<Zeroizing<String>, NotSelected> {
    let field = focused(pid).ok_or(NotSelected::Nothing)?;
    match role(&field) {
        Field::Text => {}
        Field::Password => return Err(NotSelected::Password),
        Field::Other | Field::Unknown => return Err(NotSelected::Nothing),
    }
    // Asked for first, so that nothing longer is read at all.
    let length = field.range("AXSelectedTextRange").map(|r| r.length);
    if length.is_some_and(|l| usize::try_from(l).is_ok_and(|l| l > most * 2)) {
        return Err(NotSelected::TooLong);
    }
    let text = field.text("AXSelectedText").map(Zeroizing::new);
    let text = text.filter(|t| !t.trim().is_empty());
    let text = text.ok_or(NotSelected::Nothing)?;
    match text.chars().count() > most {
        true => Err(NotSelected::TooLong),
        false => Ok(text),
    }
}

/// What stands right before the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Letter {
    /// The field begins here.
    None,
    Is(char),
    /// The app does not say, or it is no text field.
    Unknown,
}

pub fn letter_before(pid: i32) -> Letter {
    let read = || {
        let field = focused(pid).filter(|f| role(f) == Field::Text)?;
        let from = field.range("AXSelectedTextRange")?.from;
        if from == 0 {
            return Some(Letter::None);
        }
        // Two units, as an emoji has. Half a letter is not one.
        let two = (from > 1).then(|| Range {
            from: from - 2,
            length: 2,
        });
        let one = Range {
            from: from - 1,
            length: 1,
        };
        let text = [two, Some(one)]
            .into_iter()
            .flatten()
            .find_map(|r| field.text_in(r))?;
        text.chars().next_back().map(Letter::Is)
    };
    read().unwrap_or(Letter::Unknown)
}

/// The field we have typed into, for as long as it has the cursor.
pub struct Watched {
    pid: i32,
    field: Element,
}

/// More is not read at once where an app only gives everything.
const MOST_WHOLE: usize = 20_000;

impl Watched {
    pub fn now(pid: i32) -> Option<Self> {
        let field = focused(pid).filter(|f| role(f) == Field::Text)?;
        Some(Self { pid, field })
    }

    /// Whether it says how long its text is, without which nothing in it can
    /// be found.
    pub fn answers(&self) -> bool {
        use super::learn::Reader;
        self.length().is_some()
    }
}

/// Asks an app that is built from a web page to describe its fields, as it
/// does for a screen reader. Such apps say nothing of a text field until they
/// are asked this way; every other app does not know the question and leaves
/// it unanswered. Only what a field is and holds is read afterwards, as
/// anywhere else. The app keeps answering until it is closed.
pub fn wake(pid: i32) {
    // SAFETY: any process id is accepted; the result is ours to release.
    let app = unsafe { AXUIElementCreateApplication(pid) };
    if app.is_null() {
        return;
    }
    let app = Element(app);
    let name = NSString::from_str("AXManualAccessibility");
    let yes = NSNumber::new_bool(true);
    // SAFETY: a live element; NSString is CFString and a boolean NSNumber is
    // CFBoolean, both only read by the call. An app without this attribute
    // returns an error, which changes nothing.
    unsafe {
        AXUIElementSetMessagingTimeout(app.0, PATIENCE);
        AXUIElementSetAttributeValue(app.0, (&raw const *name).cast(), (&raw const *yes).cast());
    }
}

impl super::learn::Reader for Watched {
    fn is_there(&self) -> bool {
        // SAFETY: two live elements.
        let same = |f: &Element| unsafe { CFEqual(f.0, self.field.0) };
        focused(self.pid).is_some_and(|f| same(&f) && role(&f) == Field::Text)
    }

    fn cursor(&self) -> Option<usize> {
        let range = self.field.range("AXSelectedTextRange")?;
        usize::try_from(range.from + range.length).ok()
    }

    fn length(&self) -> Option<usize> {
        let whole = || {
            let whole = Zeroizing::new(self.field.text("AXValue")?);
            Some(whole.encode_utf16().count()).filter(|n| *n <= MOST_WHOLE)
        };
        self.field.number("AXNumberOfCharacters").or_else(whole)
    }

    fn all(&self) -> Option<Zeroizing<String>> {
        if self.length()? > MOST_WHOLE {
            return None;
        }
        self.field.text("AXValue").map(Zeroizing::new)
    }

    fn text(&self, from: usize, length: usize) -> Option<Zeroizing<String>> {
        let range = Range {
            from: isize::try_from(from).ok()?,
            length: isize::try_from(length).ok()?,
        };
        if let Some(text) = self.field.text_in(range) {
            return Some(Zeroizing::new(text));
        }
        if self.length()? > MOST_WHOLE {
            return None;
        }
        let whole = Zeroizing::new(self.field.text("AXValue")?);
        let units: Zeroizing<Vec<u16>> = Zeroizing::new(whole.encode_utf16().collect());
        let part = units.get(from..from.checked_add(length)?)?;
        String::from_utf16(part).ok().map(Zeroizing::new)
    }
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
