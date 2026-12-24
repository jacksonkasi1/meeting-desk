//! Writing to the clipboard. It is never read.

use objc2::rc::Retained;
use objc2_app_kit::{NSPasteboard, NSPasteboardContentsOptions, NSPasteboardTypeString};
use objc2_foundation::NSString;

/// Tests leave the person's clipboard alone.
fn board() -> Retained<NSPasteboard> {
    if cfg!(feature = "dev-harness") {
        NSPasteboard::pasteboardWithName(&NSString::from_str("meeting-desk-test"))
    } else {
        NSPasteboard::generalPasteboard()
    }
}

/// Stays on this Mac, and asks clipboard managers not to keep it. Those that
/// follow the convention of nspasteboard.org do.
pub fn write(text: &str) -> bool {
    let board = board();
    board.prepareForNewContentsWithOptions(NSPasteboardContentsOptions::CurrentHostOnly);
    let secret = NSString::from_str("org.nspasteboard.ConcealedType");
    board.setString_forType(&NSString::from_str(""), &secret);
    // SAFETY: a constant of AppKit.
    let plain = unsafe { NSPasteboardTypeString };
    board.setString_forType(&NSString::from_str(text), plain)
}
