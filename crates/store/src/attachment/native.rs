//! Text of PDF and RTF files through macOS itself.

use super::MAX_TEXT;
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{exception, msg_send};
use objc2_foundation::{NSData, NSString};
use std::ffi::CStr;
use std::panic::AssertUnwindSafe;
use std::time::{Duration, Instant};

const MAX_PAGES: usize = 2000;

/// Loaded when it is first needed: the processes that run models start from
/// the same program and must not grow by it.
fn class(framework: &CStr, name: &CStr) -> Option<&'static AnyClass> {
    // SAFETY: a system framework, whose start-up code may run on any thread.
    let handle = unsafe { libc::dlopen(framework.as_ptr(), libc::RTLD_LAZY) };
    if handle.is_null() {
        return None;
    }
    AnyClass::get(name)
}

/// An exception for a damaged file must not end the application.
fn guarded(f: impl FnOnce() -> Option<String>) -> Option<String> {
    exception::catch(AssertUnwindSafe(|| autoreleasepool(|_| f())))
        .ok()
        .flatten()
}

pub(super) fn pdf(data: &[u8], patience: Duration) -> Option<String> {
    let class = class(
        c"/System/Library/Frameworks/PDFKit.framework/PDFKit",
        c"PDFDocument",
    )?;
    let end = Instant::now() + patience;
    let data = NSData::with_bytes(data);
    guarded(|| {
        // SAFETY: the documented signatures of PDFDocument and PDFPage. Text
        // is read without a view, so scripts and links in the file do nothing.
        unsafe {
            let document: Retained<AnyObject> = {
                let new: objc2::rc::Allocated<AnyObject> = msg_send![class, alloc];
                let document: Option<Retained<AnyObject>> = msg_send![new, initWithData: &*data];
                document?
            };
            let pages: usize = msg_send![&document, pageCount];
            let mut out = String::new();
            for index in 0..pages.min(MAX_PAGES) {
                autoreleasepool(|_| {
                    let page: Option<Retained<AnyObject>> =
                        msg_send![&document, pageAtIndex: index];
                    let text: Option<Retained<NSString>> =
                        page.and_then(|page| msg_send![&page, string]);
                    if let Some(text) = text {
                        out.push_str(&text.to_string());
                        out.push('\n');
                    }
                });
                if out.len() > MAX_TEXT * 4 || Instant::now() > end {
                    break;
                }
            }
            Some(out)
        }
    })
}

pub(super) fn rtf(data: &[u8]) -> Option<String> {
    let class = class(
        c"/System/Library/Frameworks/AppKit.framework/AppKit",
        c"NSAttributedString",
    )?;
    let data = NSData::with_bytes(data);
    guarded(|| {
        // SAFETY: the documented signature. The attributes are not asked for.
        unsafe {
            let new: objc2::rc::Allocated<AnyObject> = msg_send![class, alloc];
            let none: *mut *mut AnyObject = std::ptr::null_mut();
            let text: Option<Retained<AnyObject>> =
                msg_send![new, initWithRTF: &*data, documentAttributes: none];
            let words: Retained<NSString> = msg_send![&text?, string];
            Some(words.to_string())
        }
    })
}
