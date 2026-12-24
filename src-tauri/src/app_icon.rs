//! The icon of an installed app, as a small picture for a page.

use base64::prelude::{Engine, BASE64_STANDARD};
use objc2::runtime::AnyObject;
use objc2::AnyThread;
use objc2_app_kit::{NSBitmapImageFileType, NSBitmapImageRep, NSWorkspace};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize, NSString};

/// Pixels: twice as large as it is drawn, for sharp screens.
const SIZE: f64 = 64.0;

/// Of the first of these apps that is installed, as an address with the
/// picture in it. On the main thread.
pub fn of(bundles: &[&str]) -> Option<String> {
    let workspace = NSWorkspace::sharedWorkspace();
    let path = bundles
        .iter()
        .find_map(|id| workspace.URLForApplicationWithBundleIdentifier(&NSString::from_str(id)))?
        .path()?;
    let icon = workspace.iconForFile(&path);
    let mut wanted = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(SIZE, SIZE));
    // SAFETY: the pointer is to a rectangle that outlives the call.
    let image = unsafe { icon.CGImageForProposedRect_context_hints(&mut wanted, None, None) }?;
    let rep = NSBitmapImageRep::initWithCGImage(NSBitmapImageRep::alloc(), &image);
    let options = NSDictionary::<_, AnyObject>::new();
    // SAFETY: an empty dictionary has no values of a wrong type.
    let png =
        unsafe { rep.representationUsingType_properties(NSBitmapImageFileType::PNG, &options) }?;
    let text = BASE64_STANDARD.encode(png.to_vec());
    Some(format!("data:image/png;base64,{text}"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_app_of_every_mac_has_a_small_icon_and_a_missing_one_none() {
        let icon = super::of(&["com.example.missing", "com.apple.safari"]).expect("Safari");
        assert!(icon.starts_with("data:image/png;base64,"));
        assert!(icon.len() < 60_000, "{}", icon.len());
        assert_eq!(super::of(&["com.example.missing"]), None);
    }
}
