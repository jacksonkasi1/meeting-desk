//! Where the dictated text goes: the app that was in front when it began.

use super::access::{self, Field, NotSelected, Watched};
use super::apps::{self, Kind};
use super::control::Outcome;
use super::typing::{self, Presses, Start};
use super::{clipboard, layout, on_main};
use md_types::NotTyped;
use objc2_app_kit::NSWorkspace;
use std::time::Duration;
use tauri::AppHandle;
use zeroize::Zeroizing;

/// Letters of a selected text that is changed by voice.
pub const LONGEST_SELECTION: usize = 6000;
/// An app takes in what was typed or pasted a moment later.
const BEFORE_RETURN: Duration = Duration::from_millis(150);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target {
    pid: i32,
}

/// What was typed, for as long as it can be taken back.
#[derive(Debug, Clone, Copy)]
pub struct Typed {
    pid: i32,
    after: Presses,
    /// How many letters there are to take back; `None` is left to ⌘Z.
    letters: Option<usize>,
    /// It had several lines, so whatever follows begins a new one.
    lines: bool,
}

/// What stands before the cursor, as far as we typed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Before {
    Words,
    Lines,
}

impl Typed {
    /// None unless the cursor is still behind it: the press that started the
    /// next dictation is the only one since.
    pub fn before(&self, target: Option<Target>, start: Start) -> Option<Before> {
        let same = target.is_some_and(|t| t.pid == self.pid);
        let still = Presses::now().only_start_since(&self.after, start);
        (same && still).then_some(if self.lines {
            Before::Lines
        } else {
            Before::Words
        })
    }

    pub fn can_undo(&self) -> bool {
        Presses::now().only_menu_since(&self.after)
    }
}

fn front(app: &AppHandle) -> Option<i32> {
    on_main(app, |_| {
        NSWorkspace::sharedWorkspace()
            .frontmostApplication()
            .map(|app| app.processIdentifier())
    })
    .flatten()
}

pub fn now(app: &AppHandle) -> Option<Target> {
    front(app).map(|pid| Target { pid })
}

impl Target {
    pub fn is_password(self) -> bool {
        access::allowed() && access::field(self.pid) == Field::Password
    }

    pub fn app(self, app: &AppHandle) -> apps::Known {
        apps::of(app, self.pid)
    }

    pub fn is_own(self) -> bool {
        u32::try_from(self.pid) == Ok(std::process::id())
    }

    /// The text that is selected in it now.
    pub fn selected(self) -> Result<Zeroizing<String>, NotSelected> {
        access::selected(self.pid, LONGEST_SELECTION)
    }

    /// The field with the cursor, to notice a corrected word. None in our own
    /// windows.
    pub fn watched(self) -> Option<Watched> {
        (!self.is_own() && access::allowed())
            .then(|| Watched::now(self.pid))
            .flatten()
    }

    pub fn is_in_front(self, app: &AppHandle) -> bool {
        front(app) == Some(self.pid)
    }
}

/// What to do, from what is known. Typing itself can still fail.
#[derive(Debug, PartialEq)]
enum Plan {
    Type { also_copy: bool },
    Copy(NotTyped),
    Keep(NotTyped),
}

fn plan(allowed: bool, was_allowed: bool, same: bool, field: Field) -> Plan {
    if !allowed {
        return Plan::Copy(if was_allowed {
            NotTyped::UpdateTookPermission
        } else {
            NotTyped::NoPermission
        });
    }
    match field {
        Field::Password => Plan::Keep(NotTyped::PasswordField),
        _ if !same => Plan::Copy(NotTyped::MovedAway),
        Field::Other => Plan::Copy(NotTyped::NoTextField),
        Field::Text => Plan::Type { also_copy: false },
        // It may go nowhere, so it must not be lost.
        Field::Unknown => Plan::Type { also_copy: true },
    }
}

/// How a text is to be typed.
#[derive(Default)]
pub struct Way {
    pub target: Option<Target>,
    pub was_allowed: bool,
    pub before: Option<Before>,
    /// This text is selected and is to be replaced.
    pub replaces: Option<Zeroizing<String>>,
}

/// Blocks for as long as the typing takes. Also returns the text as it was
/// typed.
pub fn insert(app: &AppHandle, way: &Way, text: &str) -> (Outcome, Option<(Typed, String)>) {
    let &Way {
        target,
        was_allowed,
        before,
        ..
    } = way;
    let front_now = now(app);
    let allowed = access::allowed();
    let field = match front_now {
        Some(target) if allowed => access::field(target.pid),
        _ => Field::Unknown,
    };
    let same = target.is_some() && target == front_now;
    let copied = |why| {
        if clipboard::write(text) {
            Outcome::Copied(why)
        } else {
            Outcome::Kept(why)
        }
    };
    let also_copy = match plan(allowed, was_allowed, same, field) {
        Plan::Copy(why) => return (copied(why), None),
        Plan::Keep(why) => return (Outcome::Kept(why), None),
        Plan::Type { also_copy } => also_copy,
    };
    let Some(Target { pid }) = target else {
        return (copied(NotTyped::MovedAway), None);
    };
    // Whatever is selected by now would be lost.
    if way
        .replaces
        .as_ref()
        .is_some_and(|old| target.is_none_or(|t| t.selected().as_ref() != Ok(old)))
    {
        return (copied(NotTyped::MovedAway), None);
    }
    let text = &joined(text, before);
    let lines = text.trim().contains('\n');
    // Typed, a line break would send a message in a chat. Pasted, it does not.
    if text.contains('\n') && clipboard::write(text) {
        if !paste(app) {
            return (Outcome::Copied(NotTyped::Interrupted), None);
        }
        let typed = Typed {
            pid,
            after: Presses::settled(),
            letters: None,
            lines,
        };
        return (Outcome::Typed, Some((typed, text.clone())));
    }
    if !typing::type_text(text, || front(app) == Some(pid)) {
        return (copied(NotTyped::MovedAway), None);
    }
    if also_copy {
        clipboard::write(text);
    }
    let typed = Typed {
        pid,
        after: Presses::settled(),
        // ⌘Z also brings back what was replaced.
        letters: typing::erasable(text).filter(|_| way.replaces.is_none()),
        lines,
    };
    (Outcome::Typed, Some((typed, text.clone())))
}

/// Presses Return, if that can only send what was just typed. Without `typed`
/// it is for what is there already.
pub fn send(app: &AppHandle, target: Option<Target>, typed: Option<&Typed>) -> bool {
    let Some(target) = target.filter(|t| !t.is_own()) else {
        return false;
    };
    std::thread::sleep(BEFORE_RETURN);
    let now = Presses::now();
    let ready = Ready {
        allowed: access::allowed(),
        same: front(app) == Some(target.pid),
        app: apps::kind(target.app(app).id.as_deref()),
        field: access::field(target.pid),
        untouched: typed
            .is_none_or(|t| t.pid == target.pid && t.after == now.without_scrolls(&t.after)),
    };
    let may = ready.may_send();
    if may {
        typing::press_return();
    }
    may
}

/// All that has to be right before Return is pressed for somebody.
struct Ready {
    allowed: bool,
    same: bool,
    app: Kind,
    field: Field,
    /// No key and no click since.
    untouched: bool,
}

impl Ready {
    fn may_send(&self) -> bool {
        self.allowed
            && self.same
            && self.untouched
            && self.app == Kind::Ordinary
            && self.field == Field::Text
    }
}

fn joined(text: &str, before: Option<Before>) -> String {
    match before {
        Some(Before::Lines) => format!("\n{text}"),
        Some(Before::Words) if text.contains('\n') => format!("\n{text}"),
        Some(Before::Words) => format!(" {text}"),
        None => text.to_owned(),
    }
}

/// Into whatever has the cursor now. False when macOS does not allow it.
pub fn paste(app: &AppHandle) -> bool {
    if !access::allowed() {
        return false;
    }
    let key = on_main(app, |_| layout::v_key());
    key.map(typing::press_with_command).is_some()
}

/// Only while nothing else was typed since; otherwise that would go instead.
/// Many apps, such as terminals, do not know ⌘Z, so letters are deleted.
pub fn undo(app: &AppHandle, typed: Typed) -> bool {
    // The menu is closing.
    std::thread::sleep(Duration::from_millis(80));
    if front(app) != Some(typed.pid) || !typed.can_undo() {
        return false;
    }
    if let Some(letters) = typed.letters {
        typing::erase(letters, || front(app) == Some(typed.pid));
        return true;
    }
    let key = on_main(app, |_| layout::z_key());
    key.map(typing::press_with_command).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_go_where_they_were_spoken_or_to_the_clipboard() {
        let ok = |same, field| plan(true, true, same, field);
        assert_eq!(ok(true, Field::Text), Plan::Type { also_copy: false });
        assert_eq!(ok(true, Field::Unknown), Plan::Type { also_copy: true });
        assert_eq!(ok(true, Field::Other), Plan::Copy(NotTyped::NoTextField));
        assert_eq!(ok(false, Field::Text), Plan::Copy(NotTyped::MovedAway));
        assert_eq!(
            plan(false, false, true, Field::Unknown),
            Plan::Copy(NotTyped::NoPermission)
        );
        assert_eq!(
            plan(false, true, true, Field::Unknown),
            Plan::Copy(NotTyped::UpdateTookPermission)
        );
    }

    #[test]
    fn a_second_dictation_does_not_stick_to_the_first() {
        let words = Some(Before::Words);
        assert_eq!(joined("And you?", words), " And you?");
        assert_eq!(joined("1. A\n2. B", words), "\n1. A\n2. B");
        assert_eq!(joined("And you?", None), "And you?");
        // It would become a part of the last point.
        assert_eq!(joined("And you?", Some(Before::Lines)), "\nAnd you?");
    }

    #[test]
    fn return_is_pressed_only_where_it_sends_the_text() {
        let ready = || Ready {
            allowed: true,
            same: true,
            app: Kind::Ordinary,
            field: Field::Text,
            untouched: true,
        };
        assert!(ready().may_send());
        let refused = [
            Ready {
                allowed: false,
                ..ready()
            },
            Ready {
                same: false,
                ..ready()
            },
            Ready {
                untouched: false,
                ..ready()
            },
            Ready {
                app: Kind::Terminal,
                ..ready()
            },
            Ready {
                app: Kind::Editor,
                ..ready()
            },
            Ready {
                app: Kind::PasswordManager,
                ..ready()
            },
            Ready {
                app: Kind::Unknown,
                ..ready()
            },
            Ready {
                field: Field::Password,
                ..ready()
            },
            Ready {
                field: Field::Other,
                ..ready()
            },
            Ready {
                field: Field::Unknown,
                ..ready()
            },
        ];
        assert!(refused.iter().all(|r| !r.may_send()));
    }

    #[test]
    fn nothing_goes_near_a_password_field() {
        for same in [true, false] {
            let plan = plan(true, true, same, Field::Password);
            assert_eq!(plan, Plan::Keep(NotTyped::PasswordField));
        }
    }
}
