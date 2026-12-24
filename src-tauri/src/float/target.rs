//! Where the dictated text goes: the app that was in front when it began.

use super::access::{self, Field};
use super::control::Outcome;
use super::typing::{self, Presses};
use super::{clipboard, layout, on_main};
use md_types::NotTyped;
use objc2_app_kit::NSWorkspace;
use std::time::Duration;
use tauri::AppHandle;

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
}

impl Typed {
    /// The cursor is still behind it, so what comes next needs a space.
    pub fn goes_on(&self, target: Option<Target>) -> bool {
        target.is_some_and(|t| t.pid == self.pid) && self.can_undo()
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

/// Blocks for as long as the typing takes.
pub fn insert(
    app: &AppHandle,
    target: Option<Target>,
    text: &str,
    was_allowed: bool,
    goes_on: bool,
) -> (Outcome, Option<Typed>) {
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
    let text = &joined(text, goes_on);
    // Typed, a line break would send a message in a chat. Pasted, it does not.
    if text.trim().contains('\n') && clipboard::write(text) {
        if !paste(app) {
            return (Outcome::Copied(NotTyped::Interrupted), None);
        }
        let typed = Typed {
            pid,
            after: Presses::settled(),
            letters: None,
        };
        return (Outcome::Typed, Some(typed));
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
        letters: typing::erasable(text),
    };
    (Outcome::Typed, Some(typed))
}

fn joined(text: &str, goes_on: bool) -> String {
    match goes_on {
        true if text.contains('\n') => format!("\n{text}"),
        true => format!(" {text}"),
        false => text.to_owned(),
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
        assert_eq!(joined("And you?", true), " And you?");
        assert_eq!(joined("1. A\n2. B", true), "\n1. A\n2. B");
        assert_eq!(joined("And you?", false), "And you?");
    }

    #[test]
    fn nothing_goes_near_a_password_field() {
        for same in [true, false] {
            let plan = plan(true, true, same, Field::Password);
            assert_eq!(plan, Plan::Keep(NotTyped::PasswordField));
        }
    }
}
