//! One modifier key, such as ⌥, tapped or held alone. macOS tells the app
//! only of changes of modifier keys, and only with the Accessibility
//! permission. Whether another key was pressed is seen from a count.

use super::control::{Input, HOLD};
use super::typing::Presses;
use md_types::ModifierKey;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_app_kit::{NSEvent, NSEventMask, NSEventModifierFlags};
use std::ptr::NonNull;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

const LOOK: Duration = Duration::from_millis(50);

fn flag(key: ModifierKey) -> NSEventModifierFlags {
    match key {
        ModifierKey::Option | ModifierKey::RightOption => NSEventModifierFlags::Option,
        ModifierKey::Control => NSEventModifierFlags::Control,
        ModifierKey::Command => NSEventModifierFlags::Command,
        ModifierKey::Shift => NSEventModifierFlags::Shift,
        ModifierKey::Function => NSEventModifierFlags::Function,
    }
}

const ALL: NSEventModifierFlags = NSEventModifierFlags::Option
    .union(NSEventModifierFlags::Control)
    .union(NSEventModifierFlags::Command)
    .union(NSEventModifierFlags::Shift)
    .union(NSEventModifierFlags::Function);

/// Removes itself from macOS when dropped, on the main thread.
pub struct Watch(pub(super) Vec<Retained<AnyObject>>);

impl Drop for Watch {
    fn drop(&mut self) {
        for monitor in &self.0 {
            // SAFETY: returned by an "add" function and removed once.
            unsafe { NSEvent::removeMonitor(monitor) };
        }
    }
}

/// On the main thread.
pub fn watch(key: ModifierKey, to: impl Fn(Input) + Send + 'static) -> Watch {
    let (changes, changed) = channel();
    let spawned = std::thread::Builder::new()
        .name("modifier-key".into())
        .spawn(move || {
            let mut lone = Lone::default();
            loop {
                let change = if lone.is_down() {
                    changed.recv_timeout(LOOK)
                } else {
                    changed.recv().map_err(|_| RecvTimeoutError::Disconnected)
                };
                let input = match change {
                    Ok(down) => lone.changed(down, Presses::now(), Instant::now()),
                    Err(RecvTimeoutError::Timeout) => lone.look(Presses::now(), Instant::now()),
                    Err(RecvTimeoutError::Disconnected) => return,
                };
                if let Some(input) = input {
                    to(input);
                }
            }
        });
    if spawned.is_err() {
        return Watch(vec![]);
    }
    let tell = move |changes: &Sender<Change>, event: &NSEvent| {
        const RIGHT_OPTION: u16 = 61;
        let flags = event.modifierFlags().intersection(ALL);
        let other_side = key == ModifierKey::RightOption && event.keyCode() != RIGHT_OPTION;
        let _ = changes.send(if !flags.contains(flag(key)) {
            Change::Up
        } else if flags == flag(key) && !other_side {
            Change::Down
        } else {
            Change::WithOthers
        });
    };
    let also = changes.clone();
    let global = block2::RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: AppKit passes a live event.
        tell(&changes, unsafe { event.as_ref() });
    });
    let local = block2::RcBlock::new(move |event: NonNull<NSEvent>| {
        // SAFETY: as above.
        tell(&also, unsafe { event.as_ref() });
        event.as_ptr()
    });
    let mask = NSEventMask::FlagsChanged;
    let elsewhere = NSEvent::addGlobalMonitorForEventsMatchingMask_handler(mask, &global);
    // SAFETY: the block returns the event it was given.
    let here = unsafe { NSEvent::addLocalMonitorForEventsMatchingMask_handler(mask, &local) };
    Watch(elsewhere.into_iter().chain(here).collect())
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Change {
    Down,
    /// Down together with another modifier.
    WithOthers,
    Up,
}

/// Decides whether the key was alone, and for how long.
#[derive(Default)]
struct Lone {
    down: Option<(Instant, Presses)>,
    holding: bool,
}

impl Lone {
    fn is_down(&self) -> bool {
        self.down.is_some()
    }

    fn changed(&mut self, change: Change, presses: Presses, now: Instant) -> Option<Input> {
        match change {
            Change::Down if self.down.is_none() => {
                self.down = Some((now, presses));
                None
            }
            Change::Down => None,
            Change::WithOthers => self.end().map(|()| Input::HoldCancel),
            Change::Up => {
                let (since, before) = self.down?;
                let alone = before == presses;
                if self.end().is_some() {
                    return Some(if alone {
                        Input::HoldEnd
                    } else {
                        Input::HoldCancel
                    });
                }
                (alone && now - since < HOLD).then_some(Input::Press { own: None })
            }
        }
    }

    fn look(&mut self, presses: Presses, now: Instant) -> Option<Input> {
        let (since, before) = self.down?;
        if before != presses {
            return self.end().map(|()| Input::HoldCancel);
        }
        if !self.holding && now - since >= HOLD {
            self.holding = true;
            return Some(Input::HoldStart);
        }
        None
    }

    /// Some if it was held long enough to listen.
    fn end(&mut self) -> Option<()> {
        self.down = None;
        std::mem::take(&mut self.holding).then_some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }

    #[test]
    fn a_tap_alone_counts_and_a_shortcut_does_not() {
        let (start, none, one) = (Instant::now(), Presses::test(0), Presses::test(1));
        let mut lone = Lone::default();
        lone.changed(Change::Down, none, start);
        let up = lone.changed(Change::Up, none, at(start, 120));
        assert!(matches!(up, Some(Input::Press { own: None })));
        // ⌥ with a letter types a special character.
        lone.changed(Change::Down, none, start);
        assert!(lone.changed(Change::Up, one, at(start, 120)).is_none());
        // ⌘⌥ is the start of a shortcut.
        lone.changed(Change::Down, none, start);
        lone.changed(Change::WithOthers, none, at(start, 50));
        assert!(lone.changed(Change::Up, none, at(start, 90)).is_none());
    }

    #[test]
    fn holding_listens_until_it_is_let_go_or_becomes_a_shortcut() {
        let (start, none, one) = (Instant::now(), Presses::test(0), Presses::test(1));
        let mut lone = Lone::default();
        lone.changed(Change::Down, none, start);
        assert!(lone.look(none, at(start, 200)).is_none());
        assert!(matches!(
            lone.look(none, at(start, 310)),
            Some(Input::HoldStart)
        ));
        assert!(lone.look(none, at(start, 360)).is_none());
        let up = lone.changed(Change::Up, none, at(start, 900));
        assert!(matches!(up, Some(Input::HoldEnd)));

        lone.changed(Change::Down, none, start);
        lone.look(none, at(start, 310));
        assert!(matches!(
            lone.look(one, at(start, 400)),
            Some(Input::HoldCancel)
        ));
        assert!(lone.changed(Change::Up, one, at(start, 500)).is_none());
    }

    #[test]
    fn a_long_press_with_another_key_is_nothing() {
        let (start, none, one) = (Instant::now(), Presses::test(0), Presses::test(1));
        let mut lone = Lone::default();
        lone.changed(Change::Down, none, start);
        assert!(lone.look(one, at(start, 100)).is_none());
        assert!(!lone.is_down());
    }
}
