//! What the keys of this keyboard are called, and where one is.
//!
//! The use of Carbon here is adapted from Handy (MIT, Copyright (c) 2025 CJ
//! Pais), src-tauri/src/input.rs. Call it on the main thread only.

use std::ffi::c_void;

/// Where V is on an American keyboard.
const ANSI_V: u16 = 9;
const KEYS: u16 = 128;
const DISPLAY: u16 = 3;
const NO_DEAD_KEYS: u32 = 1;
/// Carbon's `cmdKey` shifted right by 8.
const COMMAND: u32 = 1;

type Ref = *const c_void;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn TISCopyCurrentKeyboardLayoutInputSource() -> Ref;
    fn TISGetInputSourceProperty(source: Ref, key: Ref) -> Ref;
    static kTISPropertyUnicodeKeyLayoutData: Ref;
    fn UCKeyTranslate(
        layout: *const u8,
        code: u16,
        action: u16,
        modifiers: u32,
        keyboard: u32,
        options: u32,
        dead: *mut u32,
        max: usize,
        length: *mut usize,
        text: *mut u16,
    ) -> i32;
    fn LMGetKbdType() -> u8;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFDataGetBytePtr(data: Ref) -> *const u8;
    fn CFRelease(value: Ref);
}

struct Layout {
    source: Ref,
    bytes: *const u8,
}

impl Drop for Layout {
    fn drop(&mut self) {
        // SAFETY: the source came from a "Copy" function.
        unsafe { CFRelease(self.source) };
    }
}

impl Layout {
    fn current() -> Option<Self> {
        // SAFETY: documented calls on the main thread. The bytes live as long
        // as the source, which `Layout` keeps.
        unsafe {
            let source = TISCopyCurrentKeyboardLayoutInputSource();
            if source.is_null() {
                return None;
            }
            let mut layout = Self {
                source,
                bytes: std::ptr::null(),
            };
            let data = TISGetInputSourceProperty(source, kTISPropertyUnicodeKeyLayoutData);
            if data.is_null() {
                return None;
            }
            layout.bytes = CFDataGetBytePtr(data);
            (!layout.bytes.is_null()).then_some(layout)
        }
    }

    fn text(&self, code: u16, modifiers: u32) -> Option<String> {
        let (mut dead, mut length, mut text) = (0, 0, [0_u16; 4]);
        // SAFETY: valid layout bytes, and output of the sizes given.
        let status = unsafe {
            UCKeyTranslate(
                self.bytes,
                code,
                DISPLAY,
                modifiers,
                u32::from(LMGetKbdType()),
                NO_DEAD_KEYS,
                &mut dead,
                text.len(),
                &mut length,
                text.as_mut_ptr(),
            )
        };
        (status == 0 && length > 0)
            .then(|| String::from_utf16_lossy(&text[..length.min(text.len())]))
    }
}

/// The key that types this letter while ⌘ is held.
fn key_of(letter: &str) -> Option<u16> {
    let layout = Layout::current()?;
    (0..KEYS).find(|code| layout.text(*code, COMMAND).as_deref() == Some(letter))
}

pub fn v_key() -> u16 {
    key_of("v").unwrap_or(ANSI_V)
}

pub fn z_key() -> u16 {
    key_of("z").unwrap_or(6)
}

/// "M", "Space" or "F5".
pub fn name(code: u16) -> Option<String> {
    let special = match code {
        36 => "↩",
        48 => "⇥",
        49 => "Space",
        51 => "⌫",
        53 => "⎋",
        117 => "⌦",
        123 => "←",
        124 => "→",
        125 => "↓",
        126 => "↑",
        122 => "F1",
        120 => "F2",
        99 => "F3",
        118 => "F4",
        96 => "F5",
        97 => "F6",
        98 => "F7",
        100 => "F8",
        101 => "F9",
        109 => "F10",
        103 => "F11",
        111 => "F12",
        _ => {
            let text = Layout::current()?.text(code, 0)?;
            let text = text.trim();
            let usable = !text.is_empty() && !text.chars().any(char::is_control);
            return usable.then(|| text.to_uppercase());
        }
    };
    Some(special.to_owned())
}
