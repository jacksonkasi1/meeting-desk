//! The extra buttons of a mouse: the middle one and those at the side. macOS
//! tells of them without a permission, but the app under the pointer gets the
//! click too.

use super::modifier::Watch;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventType};
use std::ptr::NonNull;
use std::sync::Arc;

/// Left and right are needed for everything else.
pub const FIRST: u8 = 2;
pub const LAST: u8 = 31;

/// Which button, and whether it went down. On the main thread.
pub fn watch(to: impl Fn(u8, bool) + 'static) -> Watch {
    // Tests leave the person's mouse alone.
    if cfg!(feature = "dev-harness") {
        return Watch(vec![]);
    }
    let to = Arc::new(to);
    let tell = move |event: &NSEvent| {
        if let Ok(button @ FIRST..=LAST) = u8::try_from(event.buttonNumber()) {
            to(button, event.r#type() == NSEventType::OtherMouseDown);
        }
    };
    let also = tell.clone();
    let global = block2::RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: AppKit passes a live event.
        tell(unsafe { event.as_ref() });
    });
    let local = block2::RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: as above.
        also(unsafe { event.as_ref() });
        event.as_ptr()
    });
    let mask = NSEventMask::OtherMouseDown | NSEventMask::OtherMouseUp;
    let elsewhere = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
    // SAFETY: the block returns the event it was given.
    let here = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
    Watch(elsewhere.into_iter().chain(here).collect())
}
