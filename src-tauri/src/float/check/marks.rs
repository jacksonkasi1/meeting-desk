//! The lines under mistakes in the text field of another app, or one dot at
//! its corner, and the menu of each. Small windows of our own above that app:
//! nothing is drawn into it. Main thread only.

use super::plan::Shown;
use super::watch::{self, Choice, Msg};
use crate::float::place::Rect;
use md_types::IssueKind;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::*;
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, Ordering};

/// While a menu of ours is open, the click that opened it is no reason to
/// take the marks away.
pub static MENU_OPEN: AtomicBool = AtomicBool::new(false);

/// What a menu says about one mistake.
#[derive(Clone)]
pub struct Entry {
    pub kind: IssueKind,
    pub word: String,
    pub suggestions: Vec<String>,
    pub note: Option<String>,
}

thread_local! {
    static DRAWN: RefCell<Vec<Retained<NSPanel>>> = RefCell::default();
    static ENTRIES: RefCell<Vec<Entry>> = RefCell::default();
}

/// Tags of menu items: the mistake times this, plus what to do with it.
const EACH: isize = 16;
const KNOW: isize = 14;
const DISMISS: isize = 15;
/// Letters of a word shown in a menu.
const SHOWN: usize = 40;

define_class!(
    // SAFETY: NSBox may be subclassed; the one field is a plain number and
    // nothing is done on Drop.
    #[unsafe(super(NSBox))]
    #[thread_kind = MainThreadOnly]
    #[name = "MeetingDeskMark"]
    #[ivars = Cell<Option<usize>>]
    struct Mark;

    impl Mark {
        /// The first click counts, as the app in front stays in front.
        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            self.open_menu(event);
        }

        #[unsafe(method(picked:))]
        fn picked(&self, item: &NSMenuItem) {
            let tag = item.tag();
            let Ok(mistake) = usize::try_from(tag / EACH) else {
                return;
            };
            let choice = match tag % EACH {
                KNOW => Choice::Know,
                DISMISS => Choice::Dismiss,
                n => Choice::Fix(usize::try_from(n).unwrap_or(0)),
            };
            watch::tell(Msg::Pick(mistake, choice));
        }
    }
);

impl Mark {
    fn new(main: MainThreadMarker, frame: NSRect, mistake: Option<usize>) -> Retained<Self> {
        let this = Self::alloc(main).set_ivars(Cell::new(mistake));
        // SAFETY: the designated initializer of NSBox.
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }

    fn open_menu(&self, event: &NSEvent) {
        let main = self.mtm();
        let entries = ENTRIES.with_borrow(Clone::clone);
        let menu = NSMenu::new(main);
        menu.setAutoenablesItems(false);
        match self.ivars().get() {
            Some(mistake) => {
                if let Some(entry) = entries.get(mistake) {
                    self.fill(&menu, mistake, entry);
                }
            }
            // The dot stands for all of them.
            None => {
                for (mistake, entry) in entries.iter().enumerate() {
                    let title = match entry.suggestions.first() {
                        Some(first) => format!("{} → {}", short(&entry.word), short(first)),
                        None => short(&entry.word),
                    };
                    let item = self.item(&menu, &title, None);
                    let inner = NSMenu::new(main);
                    inner.setAutoenablesItems(false);
                    self.fill(&inner, mistake, entry);
                    item.setSubmenu(Some(&inner));
                }
            }
        }
        MENU_OPEN.store(true, Ordering::SeqCst);
        NSMenu::popUpContextMenu_withEvent_forView(&menu, event, self);
        MENU_OPEN.store(false, Ordering::SeqCst);
        watch::tell(Msg::MenuClosed);
    }

    fn fill(&self, menu: &NSMenu, mistake: usize, entry: &Entry) {
        let tag = |what: isize| isize::try_from(mistake).unwrap_or(0) * EACH + what;
        if let Some(note) = &entry.note {
            self.item(menu, &short(note), None).setEnabled(false);
        }
        for (n, suggestion) in entry.suggestions.iter().enumerate().take(KNOW as usize) {
            let n = isize::try_from(n).unwrap_or(0);
            self.item(menu, &short(suggestion), Some(tag(n)));
        }
        if entry.suggestions.is_empty() && entry.note.is_none() {
            self.item(menu, "No suggestion", None).setEnabled(false);
        }
        menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
        if entry.kind == IssueKind::Spelling {
            self.item(menu, "Add to Dictionary", Some(tag(KNOW)));
        }
        self.item(menu, "Dismiss", Some(tag(DISMISS)));
    }

    fn item(&self, menu: &NSMenu, title: &str, tag: Option<isize>) -> Retained<NSMenuItem> {
        let action = tag.map(|_| sel!(picked:));
        let (title, no_key) = (NSString::from_str(title), NSString::from_str(""));
        // SAFETY: the selector is a method of this class, which is the
        // target and is alive while its menu is open.
        unsafe {
            let item = menu.addItemWithTitle_action_keyEquivalent(&title, action, &no_key);
            let target: &AnyObject = self;
            item.setTarget(tag.map(|_| target));
            item.setTag(tag.unwrap_or(-1));
            item
        }
    }
}

fn short(text: &str) -> String {
    let mut short: String = text.chars().take(SHOWN).collect();
    if text.chars().count() > SHOWN {
        short.push('…');
    }
    short
}

/// A window as large as one mark, above the app in front. A click in it
/// leaves that app in front.
fn panel(main: MainThreadMarker, frame: NSRect) -> Retained<NSPanel> {
    let window = NSPanel::initWithContentRect_styleMask_backing_defer(
        NSPanel::alloc(main),
        frame,
        NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
        NSBackingStoreType::Buffered,
        false,
    );
    // SAFETY: `Retained` releases it, so closing must not.
    unsafe { window.setReleasedWhenClosed(false) };
    window.setOpaque(false);
    window.setBackgroundColor(Some(&NSColor::clearColor()));
    window.setHasShadow(false);
    window.setHidesOnDeactivate(false);
    // Said outright, so that a click also counts where nothing is drawn.
    window.setIgnoresMouseEvents(false);
    window.setLevel(NSFloatingWindowLevel);
    window.setCollectionBehavior(
        NSWindowCollectionBehavior::MoveToActiveSpace
            | NSWindowCollectionBehavior::FullScreenAuxiliary
            | NSWindowCollectionBehavior::IgnoresCycle,
    );
    window
}

fn colour(kind: IssueKind) -> Retained<NSColor> {
    match kind {
        IssueKind::Spelling => NSColor::systemRedColor(),
        IssueKind::Grammar => NSColor::systemBlueColor(),
    }
}

/// From the upper left corner of the first screen to macOS's own counting.
fn frame(place: Rect, first_screen_height: f64) -> NSRect {
    NSRect::new(
        NSPoint::new(place.x, first_screen_height - place.y - place.h),
        NSSize::new(place.w, place.h),
    )
}

fn add(main: MainThreadMarker, frame: NSRect, mistake: Option<usize>, fill: &NSColor, round: f64) {
    let window = panel(main, frame);
    let inside = NSRect::new(NSPoint::new(0.0, 0.0), frame.size);
    let mark = Mark::new(main, inside, mistake);
    mark.setBoxType(NSBoxType::Custom);
    mark.setTitlePosition(NSTitlePosition::NoTitle);
    mark.setBorderWidth(0.0);
    mark.setCornerRadius(round);
    mark.setFillColor(fill);
    window.setContentView(Some(&mark));
    window.orderFrontRegardless();
    DRAWN.with_borrow_mut(|drawn| drawn.push(window));
}

/// Replaces whatever was drawn before. `entries` has one for each mistake.
pub fn draw(shown: &Shown, entries: Vec<Entry>) {
    clear();
    let Some(main) = MainThreadMarker::new() else {
        return;
    };
    let Some(height) = NSScreen::screens(main)
        .iter()
        .next()
        .map(|s| s.frame().size.height)
    else {
        return;
    };
    match shown {
        Shown::Nothing => return,
        Shown::Lines(lines) => {
            for (mistake, line) in lines.iter().enumerate() {
                let (Some(line), Some(entry)) = (line, entries.get(mistake)) else {
                    continue;
                };
                // The lower two points are the line; the rest takes the click.
                let strip = frame(*line, height);
                let under = NSRect::new(strip.origin, NSSize::new(strip.size.width, 2.0));
                let colour = colour(entry.kind);
                add(
                    main,
                    strip,
                    Some(mistake),
                    &colour.colorWithAlphaComponent(0.06),
                    1.0,
                );
                // Drawn by a window of its own, which lets clicks through.
                let line = panel(main, under);
                line.setIgnoresMouseEvents(true);
                line.setBackgroundColor(Some(&colour.colorWithAlphaComponent(0.85)));
                line.orderFrontRegardless();
                DRAWN.with_borrow_mut(|drawn| drawn.push(line));
            }
        }
        Shown::Dot(dot) => {
            let fill = NSColor::systemRedColor().colorWithAlphaComponent(0.8);
            add(main, frame(*dot, height), None, &fill, dot.w / 2.0);
        }
    }
    ENTRIES.set(entries);
}

pub fn clear() {
    for window in DRAWN.take() {
        window.orderOut(None);
    }
    ENTRIES.with_borrow_mut(Vec::clear);
}
