//! The window of the control. It stays above every app and on every Space, and
//! a click in it leaves the app in front where it is. Main thread only, but
//! for the functions that take an `AppHandle`.

use super::place::{self, Rect, PLACES};
use super::{Float, Msg};
use md_types::{FloatForm, FloatPlace};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject};
use objc2::{define_class, AllocAnyThread, ClassType, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize};
use std::cell::{Cell, RefCell};
use std::sync::{Mutex, OnceLock, PoisonError};
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};

pub const LABEL: &str = "float";

static POINTER: OnceLock<Float> = OnceLock::new();
/// Where the window is, and which part of it counts as pointed at.
static SHOWN: Mutex<(Rect, Rect)> = Mutex::new((NOWHERE, NOWHERE));
const NOWHERE: Rect = Rect {
    x: 0.0,
    y: 0.0,
    w: 0.0,
    h: 0.0,
};
/// Where a test says the pointer is, on the screen.
static PRETENDED: Mutex<Option<(f64, f64)>> = Mutex::new(None);

define_class!(
    // SAFETY: NSPanel may be subclassed, and there are no fields and no Drop.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "MeetingDeskFloat"]
    struct FloatPanel;

    impl FloatPanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            false
        }

        #[unsafe(method(canBecomeMainWindow))]
        fn can_become_main(&self) -> bool {
            false
        }

        #[unsafe(method(mouseEntered:))]
        fn entered(&self, event: &NSEvent) {
            self.pointer(event);
        }

        #[unsafe(method(mouseMoved:))]
        fn moved(&self, event: &NSEvent) {
            self.pointer(event);
        }

        #[unsafe(method(mouseExited:))]
        fn exited(&self, _event: &NSEvent) {
            // Also sent when the window changes its size under the pointer.
            if !is_pointed() {
                tell(None);
            }
        }
    }
);

define_class!(
    // SAFETY: as above.
    #[unsafe(super(NSPanel))]
    #[thread_kind = MainThreadOnly]
    #[name = "MeetingDeskNotePanel"]
    struct NotePanel;

    impl NotePanel {
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }
    }
);

impl FloatPanel {
    fn pointer(&self, event: &NSEvent) {
        let at = event.locationInWindow();
        tell(is_pointed().then(|| (at.x, self.frame().size.height - at.y)));
    }
}

/// Whether the pointer is on the control now. On any thread.
pub fn is_pointed() -> bool {
    let pretended = *PRETENDED.lock().unwrap_or_else(PoisonError::into_inner);
    let (_, part) = *SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    part.contains(pretended.unwrap_or_else(pointer))
}

/// For tests: the pointer is at this place of the window, or far away.
#[cfg(feature = "dev-harness")]
pub fn pretend(at: Option<(f64, f64)>) {
    let (window, _) = *SHOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let at = at.map_or((f64::MIN, f64::MIN), |(x, y)| {
        (window.x + x, window.y + window.h - y)
    });
    *PRETENDED.lock().unwrap_or_else(PoisonError::into_inner) = Some(at);
}

fn tell(at: Option<(f64, f64)>) {
    if let Some(float) = POINTER.get() {
        float.send(Msg::Pointer(at));
    }
}

thread_local! {
    /// The screen it is on, without its menu bar and Dock.
    static FREE: Cell<Rect> = Cell::default();
    static MARKS: RefCell<Option<Marks>> = RefCell::default();
}

fn rect(r: NSRect) -> Rect {
    Rect {
        x: r.origin.x,
        y: r.origin.y,
        w: r.size.width,
        h: r.size.height,
    }
}

fn ns(r: Rect) -> NSRect {
    NSRect::new(NSPoint::new(r.x, r.y), NSSize::new(r.w, r.h))
}

fn pointer() -> (f64, f64) {
    let at = NSEvent::mouseLocation();
    (at.x, at.y)
}

/// The screen under the pointer: all of it, and its free part.
fn screen() -> Option<(Rect, Rect)> {
    let screens = NSScreen::screens(MainThreadMarker::new()?);
    let under = screens.iter().find(|s| rect(s.frame()).contains(pointer()));
    let screen = under.or_else(|| screens.iter().next())?;
    Some((rect(screen.frame()), rect(screen.visibleFrame())))
}

pub fn create(app: &AppHandle, float: &Float) -> tauri::Result<()> {
    let window = WebviewWindowBuilder::new(app, LABEL, WebviewUrl::App("float.html".into()))
        .title("Meeting Desk")
        .inner_size(56.0, 20.0)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .skip_taskbar(true)
        .accept_first_mouse(true)
        .focused(false)
        .visible(false)
        .build()?;
    let _ = POINTER.set(float.clone());
    become_panel(&window);
    Ok(())
}

fn native(window: &WebviewWindow) -> Option<Retained<NSWindow>> {
    let pointer = window.ns_window().ok()?.cast::<NSWindow>();
    // SAFETY: Tauri returns its live window; it is retained here.
    unsafe { Retained::retain(pointer) }
}

/// Only a panel can be clicked without bringing its app to the front. An
/// ordinary window stays one where that is not possible.
fn change_class(native: &NSWindow, ours: &AnyClass) {
    let object: &AnyObject = native;
    if ours.instance_size() > object.class().instance_size() {
        return log::warn!("a floating window is an ordinary window on this system");
    }
    // SAFETY: both are kinds of NSWindow, and an object of the old class has
    // room for all that the new one needs. Tauri keeps its own fields behind
    // that and reaches them by their place. `AnyObject::set_class` would ask
    // for the very same size, which macOS does not.
    unsafe { objc2::ffi::object_setClass(std::ptr::from_ref(object).cast_mut(), ours) };
    native.setStyleMask(native.styleMask() | NSWindowStyleMask::NonactivatingPanel);
}

/// `on_top` keeps it above the windows of every app. Otherwise it is among
/// them like any other window, and a click on another one covers it.
pub fn become_note_panel(window: &WebviewWindow, on_top: bool) {
    let Some(native) = native(window) else {
        return;
    };
    change_class(&native, NotePanel::class());
    native.setLevel(level(on_top));
    native.setHidesOnDeactivate(false);
    native.setCollectionBehavior(
        NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary,
    );
    // The page draws its own.
    for button in [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ] {
        if let Some(button) = native.standardWindowButton(button) {
            button.setHidden(true);
        }
    }
}

fn level(on_top: bool) -> NSWindowLevel {
    if on_top {
        NSFloatingWindowLevel
    } else {
        NSNormalWindowLevel
    }
}

/// Takes effect at once, wherever the window is.
pub fn keep_on_top(window: &WebviewWindow, on_top: bool) {
    if let Some(native) = native(window) {
        native.setLevel(level(on_top));
    }
}

/// Brings it in front of every window of its level, gives it the keyboard and
/// leaves the app in front as it is.
pub fn show(window: &WebviewWindow) {
    if let Some(native) = native(window) {
        native.orderFrontRegardless();
        native.makeKeyWindow();
    }
}

fn become_panel(window: &WebviewWindow) {
    let Some(native) = native(window) else {
        return;
    };
    let object: &AnyObject = &native;
    change_class(&native, FloatPanel::class());
    native.setLevel(NSStatusWindowLevel);
    native.setHidesOnDeactivate(false);
    native.setAcceptsMouseMovedEvents(true);
    native.setCollectionBehavior(
        NSWindowCollectionBehavior::CanJoinAllSpaces
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::Stationary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    let Some(view) = native.contentView() else {
        return;
    };
    let options = NSTrackingAreaOptions::MouseEnteredAndExited
        | NSTrackingAreaOptions::MouseMoved
        | NSTrackingAreaOptions::ActiveAlways
        | NSTrackingAreaOptions::InVisibleRect;
    // SAFETY: the window owns the view and so outlives the area.
    let area = unsafe {
        NSTrackingArea::initWithRect_options_owner_userInfo(
            NSTrackingArea::alloc(),
            view.bounds(),
            options,
            Some(object),
            None,
        )
    };
    view.addTrackingArea(&area);
}

/// Chooses the screen under the pointer.
pub fn choose_screen() {
    if let Some((_, free)) = screen() {
        FREE.set(free);
    }
}

pub fn draw(app: &AppHandle, form: FloatForm, place: FloatPlace, height: f64) {
    let Some(native) = app.get_webview_window(LABEL).as_ref().and_then(native) else {
        return;
    };
    if FREE.get() == Rect::default() {
        choose_screen();
    }
    let frame = match form {
        FloatForm::Dragged => place::dragged(pointer()),
        _ => place::frame(form, place, height, FREE.get()),
    };
    *SHOWN.lock().unwrap_or_else(PoisonError::into_inner) =
        (frame, place::pointed(form, place, frame));
    native.setFrame_display(ns(frame), true);
    native.orderFrontRegardless();
}

pub fn hide(app: &AppHandle) {
    if let Some(native) = app.get_webview_window(LABEL).as_ref().and_then(native) {
        native.orderOut(None);
    }
}

/// The three places shown while the control is dragged.
struct Marks {
    window: Retained<NSPanel>,
    shapes: Vec<(FloatPlace, Retained<NSBox>)>,
    screen: Rect,
}

const QUIET: f64 = 0.45;
const CHOSEN: f64 = 0.85;

impl Marks {
    fn new(screen: Rect, free: Rect) -> Option<Self> {
        let main = MainThreadMarker::new()?;
        let window = NSPanel::initWithContentRect_styleMask_backing_defer(
            NSPanel::alloc(main),
            ns(screen),
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        // SAFETY: `Retained` releases it, so closing must not.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::colorWithWhite_alpha(0.0, 0.35)));
        window.setIgnoresMouseEvents(true);
        window.setHidesOnDeactivate(false);
        // Right below the control itself.
        window.setLevel(NSStatusWindowLevel - 1);
        window.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        let content = window.contentView()?;
        let shapes = PLACES
            .into_iter()
            .map(|place| {
                let mark = place::mark(place, free);
                let inside = Rect {
                    x: mark.x - screen.x,
                    y: mark.y - screen.y,
                    ..mark
                };
                let shape = NSBox::initWithFrame(NSBox::alloc(main), ns(inside));
                shape.setBoxType(NSBoxType::Custom);
                shape.setTitlePosition(NSTitlePosition::NoTitle);
                shape.setBorderWidth(0.0);
                shape.setCornerRadius(inside.w.min(inside.h) / 2.0);
                content.addSubview(&shape);
                (place, shape)
            })
            .collect();
        window.orderFrontRegardless();
        Some(Self {
            window,
            shapes,
            screen,
        })
    }

    fn choose(&self, chosen: FloatPlace) {
        for (place, shape) in &self.shapes {
            let light = if *place == chosen { CHOSEN } else { QUIET };
            shape.setFillColor(&NSColor::colorWithWhite_alpha(1.0, light));
        }
    }
}

impl Drop for Marks {
    fn drop(&mut self) {
        self.window.orderOut(None);
    }
}

/// Moves the mark to the pointer. Returns where it would go, and whether the
/// button is still pressed.
pub fn follow(app: &AppHandle) -> Option<(FloatPlace, bool)> {
    let (screen, free) = screen()?;
    let chosen = place::nearest(pointer(), free);
    MARKS.with_borrow_mut(|marks| {
        if marks.as_ref().is_none_or(|m| m.screen != screen) {
            *marks = Marks::new(screen, free);
        }
        if let Some(marks) = marks {
            marks.choose(chosen);
        }
    });
    draw(app, FloatForm::Dragged, chosen, 0.0);
    Some((chosen, NSEvent::pressedMouseButtons() & 1 != 0))
}

pub fn end_drag() {
    MARKS.set(None);
    choose_screen();
}

/// Puts the card for a selected text under that text, on its screen. `text`
/// is where the app says the text is, counted from the upper left corner of
/// the first screen; without it the card goes to the screen under the pointer.
pub fn place_card(window: &WebviewWindow, text: Option<Rect>) {
    use super::card::place::{corner, from_top, is_text};
    let (Some(native), Some(main)) = (native(window), MainThreadMarker::new()) else {
        return;
    };
    let screens = NSScreen::screens(main);
    let first = screens.iter().next().map(|s| s.frame().size.height);
    let text = text.zip(first).map(|(text, height)| from_top(text, height));
    let of_text = text.and_then(|text| {
        let screen = screens.iter().find(|s| is_text(text, rect(s.frame())))?;
        Some((Some(text), rect(screen.visibleFrame())))
    });
    let Some((text, free)) = of_text.or_else(|| screen().map(|(_, free)| (None, free))) else {
        return;
    };
    let size = native.frame().size;
    let (x, y) = corner(text, (size.width, size.height), free);
    native.setFrameOrigin(NSPoint::new(x, y));
}
