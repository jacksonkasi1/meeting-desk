//! The chosen shortcuts: what macOS is asked to watch, and what they are
//! called. Everything here runs on the main thread.

use super::hotkey::{self, HotKey};
use super::{layout, modifier, mouse, Float, Msg};
use md_types::*;
use std::cell::RefCell;
use tauri::{AppHandle, Emitter};

#[derive(Default)]
struct Watched {
    keys: Vec<HotKey>,
    lone: Option<modifier::Watch>,
    mouse: Option<modifier::Watch>,
    escape: Option<HotKey>,
}

thread_local! {
    static WATCHED: RefCell<Watched> = RefCell::default();
}

const DICTATE: u32 = 1;
const NOTETAKER: u32 = 2;
const QUICK_NOTES: u32 = 3;
const ESCAPE: u32 = 4;
const PASTE_LAST: u32 = 5;
const REWRITE: u32 = 6;
const IMPROVE: u32 = 7;
const ESCAPE_KEY: u16 = 53;
/// D, until the lone key may be used.
const INSTEAD: u16 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pressed {
    Action(FloatAction),
    Escape,
}

/// What Carbon's number stands for.
pub fn which(id: u32) -> Option<Pressed> {
    Some(match id {
        DICTATE => Pressed::Action(FloatAction::Dictate),
        NOTETAKER => Pressed::Action(FloatAction::Notetaker),
        QUICK_NOTES => Pressed::Action(FloatAction::QuickNotes),
        PASTE_LAST => Pressed::Action(FloatAction::PasteLast),
        REWRITE => Pressed::Action(FloatAction::Rewrite),
        IMPROVE => Pressed::Action(FloatAction::Improve),
        ESCAPE => Pressed::Escape,
        _ => return None,
    })
}

pub fn stop() {
    WATCHED.with_borrow_mut(|w| {
        w.keys.clear();
        w.lone = None;
        w.mouse = None;
    });
}

/// Nothing works while a new one is being chosen. The page hears of keys, but
/// cannot tell the buttons of a mouse apart.
pub fn choose(app: &AppHandle) {
    stop();
    let app = app.clone();
    let watch = mouse::watch(move |button, down| {
        if down {
            let _ = app.emit_to("main", "mouse-pressed", button);
        }
    });
    WATCHED.with_borrow_mut(|w| w.mouse = Some(watch));
}

/// Replaces everything that was watched before.
pub fn watch(settings: &FloatingSettings, allowed: bool, float: &Float) -> Vec<ShortcutInfo> {
    stop();
    let mut buttons = vec![];
    let infos = [
        (FloatAction::Dictate, DICTATE, &settings.dictate),
        (FloatAction::Notetaker, NOTETAKER, &settings.notetaker),
        (FloatAction::QuickNotes, QUICK_NOTES, &settings.quick_notes),
        (FloatAction::PasteLast, PASTE_LAST, &settings.paste_last),
        (FloatAction::Rewrite, REWRITE, &settings.rewrite),
        (FloatAction::Improve, IMPROVE, &settings.improve),
    ]
    .into_iter()
    .map(|(action, id, shortcut)| {
        let (label, problem) = match shortcut {
            None => (None, None),
            Some(Shortcut::Keys { modifiers, code }) => combination(id, modifiers, *code),
            Some(Shortcut::Mouse {
                button: button @ mouse::FIRST..=mouse::LAST,
            }) => {
                buttons.push((*button, id));
                (Some(mouse_name(*button)), None)
            }
            Some(Shortcut::Mouse { .. }) => (None, Some(ShortcutProblem::Invalid)),
            // A lone key can also be held, which only dictation knows.
            Some(Shortcut::Modifier { .. }) if action != FloatAction::Dictate => {
                (None, Some(ShortcutProblem::Invalid))
            }
            Some(Shortcut::Modifier { key }) if allowed => {
                let float = float.clone();
                let watch = modifier::watch(*key, move |input| float.send(Msg::Control(input)));
                WATCHED.with_borrow_mut(|w| w.lone = Some(watch));
                (Some(sign(*key).to_owned()), None)
            }
            Some(Shortcut::Modifier { .. }) => {
                let (label, _) = combination(id, &[ModifierKey::Option], INSTEAD);
                (label, Some(ShortcutProblem::NeedsAccessibility))
            }
        };
        ShortcutInfo {
            action,
            label,
            problem,
        }
    })
    .collect();
    if !buttons.is_empty() {
        let float = float.clone();
        let watch = mouse::watch(move |pressed, down| {
            for (_, id) in buttons.iter().filter(|(button, _)| *button == pressed) {
                float.send(Msg::Key(*id, down));
            }
        });
        WATCHED.with_borrow_mut(|w| w.mouse = Some(watch));
    }
    infos
}

/// Counted from one, as on the boxes of mice.
fn mouse_name(button: u8) -> String {
    match button {
        2 => "Middle click".to_owned(),
        _ => format!("Mouse {}", button + 1),
    }
}

/// Only while something can be cancelled, since the app in front does not get
/// the key then.
pub fn watch_escape(on: bool) {
    WATCHED.with_borrow_mut(|w| {
        if on != w.escape.is_some() {
            w.escape = on.then(|| HotKey::new(ESCAPE, ESCAPE_KEY, 0)).flatten();
        }
    });
}

fn combination(
    id: u32,
    modifiers: &[ModifierKey],
    code: u16,
) -> (Option<String>, Option<ShortcutProblem>) {
    let Some(name) = layout::name(code).filter(|_| is_valid(modifiers, code)) else {
        return (None, Some(ShortcutProblem::Invalid));
    };
    let mask = modifiers.iter().fold(0, |all, key| all | carbon(*key));
    match HotKey::new(id, code, mask) {
        Some(key) => {
            WATCHED.with_borrow_mut(|w| w.keys.push(key));
            (Some(label(modifiers, &name)), None)
        }
        None => (None, Some(ShortcutProblem::Taken)),
    }
}

/// A key alone would be lost to every other app, and ⌘ with a letter belongs
/// to the app in front.
fn is_valid(modifiers: &[ModifierKey], code: u16) -> bool {
    let has = |key| modifiers.contains(&key);
    let function_key = matches!(code, 96..=101 | 103 | 109 | 111 | 118 | 120 | 122);
    let strong = has(ModifierKey::Option)
        || has(ModifierKey::Control)
        || (has(ModifierKey::Command) && has(ModifierKey::Shift));
    code < 128 && !has(ModifierKey::Function) && (strong || function_key)
}

fn label(modifiers: &[ModifierKey], name: &str) -> String {
    // The order in which macOS writes them.
    let order = [
        ModifierKey::Control,
        ModifierKey::Option,
        ModifierKey::RightOption,
        ModifierKey::Shift,
        ModifierKey::Command,
    ];
    let signs = order.into_iter().filter(|key| modifiers.contains(key));
    let mut label: String = signs.map(sign).collect();
    label.push_str(name);
    label
}

fn sign(key: ModifierKey) -> &'static str {
    match key {
        ModifierKey::Option => "⌥",
        ModifierKey::RightOption => "Right ⌥",
        ModifierKey::Control => "⌃",
        ModifierKey::Command => "⌘",
        ModifierKey::Shift => "⇧",
        ModifierKey::Function => "fn",
    }
}

fn carbon(key: ModifierKey) -> u32 {
    match key {
        ModifierKey::Option | ModifierKey::RightOption => hotkey::OPTION,
        ModifierKey::Control => hotkey::CONTROL,
        ModifierKey::Command => hotkey::COMMAND,
        ModifierKey::Shift => hotkey::SHIFT,
        ModifierKey::Function => 0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ModifierKey::*;

    #[test]
    fn a_shortcut_must_not_take_a_key_from_other_apps() {
        assert!(is_valid(&[Option], 46));
        assert!(is_valid(&[Control, Shift], 46));
        assert!(is_valid(&[Command, Shift], 46));
        assert!(is_valid(&[], 96), "F5");
        assert!(!is_valid(&[], 46));
        assert!(!is_valid(&[Shift], 46));
        assert!(!is_valid(&[Command], 46));
        assert!(!is_valid(&[Option], 200));
    }

    #[test]
    fn signs_stand_in_the_order_of_macos() {
        assert_eq!(label(&[Command, Shift, Option], "M"), "⌥⇧⌘M");
    }
}
