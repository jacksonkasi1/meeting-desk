//! What the control does next. No macOS calls and no clock of its own, so
//! every case can be tested.

use md_engine::Dictated;
use md_types::*;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

/// Shorter is a tap, which starts or ends. Longer listens until it is let go.
pub const HOLD: Duration = Duration::from_millis(300);
const LEAVE: Duration = Duration::from_millis(400);
const DONE: Duration = Duration::from_millis(900);
const CARD: Duration = Duration::from_secs(8);
/// Even under a pointer that was left there.
const LONGEST: Duration = Duration::from_secs(30);
const SLOW_MODEL: Duration = Duration::from_secs(2);
/// How often a message under the pointer is looked at again.
const AGAIN: Duration = Duration::from_secs(1);

pub enum Input {
    /// A button or a tapped key. `own` is our window whose field gets the
    /// text; otherwise it goes to the app in front.
    Press {
        own: Option<String>,
    },
    /// As a press, but what is said changes the selected text.
    Rewrite,
    /// The last dictation once more, or None if it is forgotten.
    Again {
        own: Option<String>,
        text: Option<Zeroizing<String>>,
    },
    /// Something could not even begin.
    Trouble {
        error: AppError,
        help: Option<DictationHelp>,
    },
    KeyDown,
    KeyUp,
    HoldStart,
    HoldEnd,
    /// Another key was pressed too, so it was a shortcut.
    HoldCancel,
    /// Dictation could not begin.
    Refused {
        id: u32,
        error: AppError,
        help: Option<DictationHelp>,
    },
    Hearing,
    ModelReady,
    Ended(Option<AppError>),
    Text {
        id: u32,
        result: Result<Dictated>,
    },
    Inserted {
        id: u32,
        outcome: Outcome,
    },
    /// Thrown away, as asked for with the button.
    Cancel,
    /// Esc: do not type it, but lose nothing that was said. A slip of the
    /// finger must not cost a long dictation.
    Escape,
    Keep,
    Dismiss,
    /// The text is on the clipboard now.
    Copied,
    /// It was pasted or taken back, so nothing is left to show.
    Settled,
    /// The screen was locked, or the Mac goes to sleep.
    Locked,
    Due {
        id: u32,
        timer: Timer,
    },
    Pointer(bool),
    DragStart,
    DragEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Typed,
    Copied(NotTyped),
    /// Neither typed nor copied, such as in a password field.
    Kept(NotTyped),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    Hide,
    SlowModel,
    Shrink,
}

#[derive(PartialEq)]
pub enum Effect {
    Start {
        id: u32,
        own: Option<String>,
        /// It is for the selected text.
        rewrites: bool,
    },
    Finish {
        id: u32,
    },
    Cancel,
    /// Only remembered, and put in the history: it was ended with Esc and
    /// the next dictation has begun since.
    Remember {
        id: u32,
        text: Zeroizing<String>,
        spoken: Zeroizing<String>,
    },
    Insert {
        id: u32,
        own: Option<String>,
        /// Empty if only "send it" was said.
        text: Zeroizing<String>,
        /// Before it was improved.
        spoken: Zeroizing<String>,
        /// Press Return after it.
        send: bool,
        /// Why it must not be typed, whatever is in front.
        instead: Option<NotTyped>,
    },
    After {
        id: u32,
        timer: Timer,
        wait: Duration,
    },
}

pub struct Control {
    id: u32,
    status: DictationStatus,
    own: Option<String>,
    rewrites: bool,
    /// Not a rewrite, and not something that could not begin.
    is_dictation: bool,
    /// The last text, for Copy, Paste and Keep.
    text: Zeroizing<String>,
    /// Why listening ended early.
    trouble: Option<AppError>,
    locked: bool,
    /// Ended with Esc, so it is shown and kept but never typed.
    escaped: bool,
    /// Ended with Esc and still being written while a later one has begun.
    /// Each is over within the time a text may take, so they are few.
    left: Vec<u32>,
    keep: bool,
    ready: bool,
    /// The model takes long enough to say so.
    slow: bool,
    /// When a card or a failure goes, whatever the pointer does.
    until: Option<Instant>,
    key_down: Option<Instant>,
    inside: bool,
    open: bool,
    /// Counts the times the pointer left, so that an old timer does nothing.
    leaves: u32,
    dragged: bool,
}

impl Default for Control {
    fn default() -> Self {
        Self {
            id: 0,
            status: DictationStatus::Idle,
            own: None,
            rewrites: false,
            is_dictation: false,
            text: Zeroizing::default(),
            trouble: None,
            locked: false,
            escaped: false,
            left: vec![],
            keep: false,
            ready: false,
            slow: false,
            until: None,
            key_down: None,
            inside: false,
            open: false,
            leaves: 0,
            dragged: false,
        }
    }
}

impl Control {
    pub fn form(&self) -> FloatForm {
        if self.dragged {
            return FloatForm::Dragged;
        }
        match self.shown() {
            DictationStatus::Idle if self.open => FloatForm::Open,
            DictationStatus::Idle => FloatForm::Rest,
            DictationStatus::Card { .. } | DictationStatus::Failed { .. } => FloatForm::Card,
            _ => FloatForm::Live,
        }
    }

    /// What the floating control shows: nothing while one of our own windows
    /// is dictated into, since that window shows it.
    pub fn shown(&self) -> DictationStatus {
        match self.own {
            Some(_) => DictationStatus::Idle,
            None => self.status.clone(),
        }
    }

    pub fn own(&self) -> Option<(&str, &DictationStatus)> {
        self.own.as_deref().map(|own| (own, &self.status))
    }

    pub fn id(&self) -> u32 {
        self.id
    }

    /// What is said now is for the selected text.
    pub fn rewrites(&self) -> bool {
        self.rewrites
    }

    /// Whether it still believes that the pointer is on it.
    pub fn is_inside(&self) -> bool {
        self.inside
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether one that was ended with Esc is still being written.
    pub fn has_left(&self) -> bool {
        !self.left.is_empty()
    }

    /// The card of a dictation that was ended with Esc, which Esc closes.
    pub fn shows_escaped(&self) -> bool {
        let escaped = Some(NotTyped::Escaped);
        matches!(self.status, DictationStatus::Card { why, .. } if why == escaped)
    }

    /// The words of one ended with Esc are on their way and go nowhere but
    /// into the history, so the next one need not wait for them.
    fn leaves(&self) -> bool {
        self.escaped
            && self.is_dictation
            && matches!(self.status, DictationStatus::Finishing { .. })
    }

    /// From the press until the text is there.
    pub fn is_busy(&self) -> bool {
        self.is_listening() || matches!(self.status, DictationStatus::Finishing { .. })
    }

    fn is_listening(&self) -> bool {
        matches!(
            self.status,
            DictationStatus::Starting { .. } | DictationStatus::Listening { .. }
        )
    }

    pub fn handle(&mut self, input: Input, now: Instant) -> Vec<Effect> {
        match input {
            Input::Press { own } => self.toggle(own),
            Input::Rewrite if self.is_busy() => self.finish(),
            Input::Rewrite => {
                self.rest();
                self.begin(None, true)
            }
            Input::Again { own, text } if !self.is_busy() => {
                self.until = Some(now + LONGEST);
                self.again(own, text)
            }
            Input::Trouble { error, help } if !self.is_busy() => {
                self.rest();
                self.id += 1;
                self.until = Some(now + LONGEST);
                self.fail(error, help)
            }
            Input::KeyDown => {
                if self.key_down.is_some() {
                    return vec![]; // It repeats while it is held.
                }
                let listened = self.is_listening();
                let effects = self.toggle(None);
                if !listened && self.is_listening() {
                    self.key_down = Some(now);
                }
                effects
            }
            Input::KeyUp => match self.key_down.take() {
                Some(since) if now - since >= HOLD => self.finish(),
                _ => vec![],
            },
            Input::HoldStart if !self.is_busy() || self.leaves() => self.start(None),
            Input::HoldEnd => self.finish(),
            Input::HoldCancel | Input::Cancel => self.cancel(),
            Input::Escape => self.escape(),
            Input::Refused { id, error, help } if id == self.id => {
                self.until = Some(now + LONGEST);
                self.fail(error, help)
            }
            Input::Hearing => {
                let DictationStatus::Starting { id } = self.status else {
                    return vec![];
                };
                self.status = DictationStatus::Listening {
                    id,
                    held: self.key_down.is_some(),
                    waiting_for_model: self.slow && !self.ready,
                };
                vec![]
            }
            Input::ModelReady => {
                self.ready = true;
                self.show_waiting();
                vec![]
            }
            Input::Ended(error) => {
                self.trouble = error;
                self.finish()
            }
            Input::Text { id, result } if self.left.contains(&id) => {
                self.left.retain(|left| *left != id);
                match result {
                    Ok(Dictated { text, spoken, .. }) if !text.trim().is_empty() => {
                        vec![Effect::Remember { id, text, spoken }]
                    }
                    _ => vec![],
                }
            }
            Input::Text { id, result } if self.is_finishing(id) => {
                self.until = Some(now + LONGEST);
                self.heard(result)
            }
            Input::Inserted { id, outcome } if self.is_finishing(id) => self.inserted(outcome),
            Input::Keep => self.keep(),
            Input::Copied => {
                if let DictationStatus::Card { copied, why, .. } = &mut self.status {
                    *copied = true;
                    *why = None;
                }
                vec![]
            }
            Input::Dismiss | Input::Settled if !self.is_busy() => {
                self.rest();
                vec![]
            }
            Input::Locked => {
                self.locked = true;
                self.finish()
            }
            Input::Due { id, timer } => self.due(id, timer, now),
            Input::Pointer(inside) => self.pointer(inside),
            Input::DragStart => {
                self.dragged = true;
                self.open = false;
                vec![]
            }
            Input::DragEnd => {
                self.dragged = false;
                self.inside = false;
                vec![]
            }
            _ => vec![],
        }
    }

    fn toggle(&mut self, own: Option<String>) -> Vec<Effect> {
        if self.is_listening() {
            self.finish()
        } else if self.is_busy() && !self.leaves() {
            vec![]
        } else {
            self.start(own)
        }
    }

    fn start(&mut self, own: Option<String>) -> Vec<Effect> {
        if self.leaves() {
            self.left.push(self.id);
        }
        self.rest();
        self.begin(own, false)
    }

    fn begin(&mut self, own: Option<String>, rewrites: bool) -> Vec<Effect> {
        self.id += 1;
        self.own = own;
        self.rewrites = rewrites;
        self.is_dictation = !rewrites;
        self.open = false;
        self.status = DictationStatus::Starting { id: self.id };
        vec![
            Effect::Start {
                id: self.id,
                own: self.own.clone(),
                rewrites,
            },
            self.after(Timer::SlowModel, SLOW_MODEL),
        ]
    }

    fn finish(&mut self) -> Vec<Effect> {
        if !self.is_listening() {
            return vec![];
        }
        self.key_down = None;
        self.status = DictationStatus::Finishing { id: self.id };
        vec![Effect::Finish { id: self.id }]
    }

    fn cancel(&mut self) -> Vec<Effect> {
        let busy = self.is_busy();
        self.rest();
        // An answer that is on its way belongs to nothing now.
        self.id += 1;
        if busy {
            vec![Effect::Cancel]
        } else {
            vec![]
        }
    }

    /// Esc never types. A dictation is still written, shown and kept; anything
    /// else is given up, and the card Esc left behind is closed by the next.
    fn escape(&mut self) -> Vec<Effect> {
        if self.shows_escaped() {
            self.rest();
            return vec![];
        }
        if !self.is_busy() || !self.is_dictation {
            return self.cancel();
        }
        self.escaped = true;
        self.finish()
    }

    fn rest(&mut self) {
        self.escaped = false;
        self.status = DictationStatus::Idle;
        self.own = None;
        self.rewrites = false;
        self.is_dictation = false;
        self.text = Zeroizing::default();
        self.trouble = None;
        self.locked = false;
        self.keep = false;
        self.ready = false;
        self.slow = false;
        self.until = None;
        self.key_down = None;
    }

    fn show_waiting(&mut self) {
        if let DictationStatus::Listening {
            waiting_for_model, ..
        } = &mut self.status
        {
            *waiting_for_model = self.slow && !self.ready;
        }
    }

    fn is_finishing(&self, id: u32) -> bool {
        self.status == DictationStatus::Finishing { id }
    }

    fn again(&mut self, own: Option<String>, text: Option<Zeroizing<String>>) -> Vec<Effect> {
        let until = self.until;
        self.rest();
        self.until = until;
        self.id += 1;
        let Some(text) = text else {
            let error = AppError::new(ErrorCode::NotFound, "There is no dictation to paste.")
                .with_action(
                "Dictate something first. Without a history, the last one is kept for 10 minutes.",
            );
            return self.fail(error, None);
        };
        self.own = own;
        self.status = DictationStatus::Finishing { id: self.id };
        self.text = text.clone();
        vec![Effect::Insert {
            id: self.id,
            own: self.own.clone(),
            spoken: text.clone(),
            text,
            send: false,
            instead: None,
        }]
    }

    fn heard(&mut self, result: Result<Dictated>) -> Vec<Effect> {
        let Dictated { text, spoken, send } = match result {
            Ok(heard) => heard,
            Err(error) => return self.fail(error, None),
        };
        let instead = if self.escaped {
            Some(NotTyped::Escaped)
        } else if self.locked {
            Some(NotTyped::Locked)
        } else {
            self.trouble.as_ref().map(|_| NotTyped::Interrupted)
        };
        // Our own windows send nothing, and neither does half a dictation.
        let send = send && self.own.is_none() && instead.is_none();
        if text.trim().is_empty() && !send {
            return match self.trouble.take() {
                Some(error) => self.fail(error, None),
                None => {
                    self.rest();
                    vec![]
                }
            };
        }
        self.text = text.clone();
        vec![Effect::Insert {
            id: self.id,
            own: self.own.clone(),
            text,
            spoken,
            send,
            instead,
        }]
    }

    fn inserted(&mut self, outcome: Outcome) -> Vec<Effect> {
        let id = self.id;
        match outcome {
            Outcome::Typed if self.keep && self.own.is_none() && !self.text.is_empty() => {
                self.card(false, None)
            }
            Outcome::Typed if self.own.is_some() => {
                self.status = DictationStatus::Done { id };
                vec![self.after(Timer::Hide, DONE)]
            }
            // The words are in the text, so there is nothing to say.
            Outcome::Typed => {
                self.rest();
                vec![]
            }
            Outcome::Copied(why) => self.card(true, Some(why)),
            Outcome::Kept(why) => self.card(false, Some(why)),
        }
    }

    fn keep(&mut self) -> Vec<Effect> {
        match self.status {
            DictationStatus::Done { .. } => self.card(false, None),
            _ => {
                self.keep = self.is_busy();
                vec![]
            }
        }
    }

    fn card(&mut self, copied: bool, why: Option<NotTyped>) -> Vec<Effect> {
        self.status = DictationStatus::Card {
            id: self.id,
            text: self.text.to_string(),
            copied,
            why,
        };
        vec![self.after(Timer::Hide, CARD)]
    }

    fn fail(&mut self, error: AppError, help: Option<DictationHelp>) -> Vec<Effect> {
        self.key_down = None;
        self.status = DictationStatus::Failed {
            id: self.id,
            error,
            help,
            again: self.is_dictation,
        };
        vec![self.after(Timer::Hide, CARD)]
    }

    fn due(&mut self, id: u32, timer: Timer, now: Instant) -> Vec<Effect> {
        match timer {
            Timer::Shrink => {
                if id == self.leaves && !self.inside {
                    self.open = false;
                }
                vec![]
            }
            Timer::SlowModel => {
                if id == self.id {
                    self.slow = true;
                    self.show_waiting();
                }
                vec![]
            }
            Timer::Hide if id == self.id && !self.is_busy() => {
                if self.inside && self.until.is_some_and(|until| now < until) {
                    return vec![self.after(Timer::Hide, AGAIN)];
                }
                self.rest();
                vec![]
            }
            Timer::Hide => vec![],
        }
    }

    fn pointer(&mut self, inside: bool) -> Vec<Effect> {
        if self.dragged || inside == self.inside {
            return vec![];
        }
        self.inside = inside;
        if inside {
            self.open = true;
            return vec![];
        }
        self.leaves += 1;
        vec![Effect::After {
            id: self.leaves,
            timer: Timer::Shrink,
            wait: LEAVE,
        }]
    }

    fn after(&self, timer: Timer, wait: Duration) -> Effect {
        Effect::After {
            id: self.id,
            timer,
            wait,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Desk {
        control: Control,
        now: Instant,
    }

    impl Desk {
        fn new() -> Self {
            Self {
                control: Control::default(),
                now: Instant::now(),
            }
        }

        fn after(&mut self, ms: u64, input: Input) -> Vec<Effect> {
            self.now += Duration::from_millis(ms);
            self.control.handle(input, self.now)
        }

        fn listening(own: Option<&str>) -> Self {
            let mut desk = Self::new();
            let own = own.map(str::to_owned);
            assert_eq!(desk.after(0, Input::Press { own }).len(), 2);
            desk.after(50, Input::Hearing);
            assert!(desk.control.is_listening());
            desk
        }

        fn heard(&mut self, text: &str) -> Vec<Effect> {
            let id = self.control.id;
            self.after(
                100,
                Input::Text {
                    id,
                    result: said(text, false),
                },
            )
        }

        fn inserted(&mut self, outcome: Outcome) -> Vec<Effect> {
            let id = self.control.id;
            self.after(10, Input::Inserted { id, outcome })
        }

        fn hide(&mut self) -> Vec<Effect> {
            let (id, timer) = (self.control.id, Timer::Hide);
            self.after(8000, Input::Due { id, timer })
        }
    }

    fn said(text: &str, send: bool) -> Result<Dictated> {
        Ok(Dictated {
            text: Zeroizing::new(text.to_owned()),
            spoken: Zeroizing::new(text.to_owned()),
            send,
        })
    }

    fn press() -> Input {
        Input::Press { own: None }
    }

    #[test]
    fn a_press_starts_and_the_next_one_types() {
        let mut desk = Desk::listening(None);
        assert_eq!(desk.control.form(), FloatForm::Live);
        assert!(desk.after(900, press()) == vec![Effect::Finish { id: 1 }]);
        // Presses in quick succession change nothing.
        assert!(desk.after(10, press()).is_empty());
        let insert = desk.heard("Hello");
        assert!(
            matches!(&insert[..], [Effect::Insert { text, instead: None, .. }] if **text == "Hello")
        );
        assert!(desk.inserted(Outcome::Typed).is_empty());
        assert_eq!(
            desk.control.shown(),
            DictationStatus::Idle,
            "nothing pops up"
        );
        assert_eq!(desk.control.form(), FloatForm::Rest);
        assert!(desk.control.text().is_empty(), "nothing is kept");
    }

    #[test]
    fn a_held_key_listens_until_it_is_let_go() {
        let mut desk = Desk::new();
        desk.after(0, Input::KeyDown);
        desk.after(40, Input::Hearing);
        assert!(matches!(
            desk.control.shown(),
            DictationStatus::Listening { held: true, .. }
        ));
        assert!(desk.after(30, Input::KeyDown).is_empty(), "it repeats");
        assert!(desk.after(800, Input::KeyUp) == vec![Effect::Finish { id: 1 }]);
    }

    #[test]
    fn a_tapped_key_starts_and_the_next_tap_ends() {
        let mut desk = Desk::new();
        desk.after(0, Input::KeyDown);
        assert!(desk.after(100, Input::KeyUp).is_empty());
        assert!(desk.after(2000, Input::KeyDown) == vec![Effect::Finish { id: 1 }]);
        assert!(desk.after(500, Input::KeyUp).is_empty());
    }

    #[test]
    fn a_shortcut_with_the_held_key_types_nothing() {
        let mut desk = Desk::new();
        desk.after(0, Input::HoldStart);
        assert!(desk.after(50, Input::HoldCancel) == vec![Effect::Cancel]);
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
    }

    #[test]
    fn a_late_answer_belongs_to_nothing() {
        let mut desk = Desk::listening(None);
        desk.after(10, press());
        assert!(desk.after(10, Input::Cancel) == vec![Effect::Cancel]);
        desk.after(10, press());
        desk.after(10, press());
        let result = said("old", false);
        assert!(desk.after(10, Input::Text { id: 1, result }).is_empty());
        let timer = Timer::Hide;
        desk.after(10, Input::Due { id: 1, timer });
        assert!(desk.control.is_busy());
    }

    #[test]
    fn what_was_not_typed_is_shown_and_stays_while_pointed_at() {
        let mut desk = Desk::listening(None);
        desk.after(10, press());
        desk.heard("Hello");
        desk.inserted(Outcome::Copied(NotTyped::NoTextField));
        assert_eq!(desk.control.form(), FloatForm::Card);
        assert!(matches!(
            desk.control.shown(),
            DictationStatus::Card { copied: true, why: Some(NotTyped::NoTextField), text, .. } if text == "Hello"
        ));
        desk.after(10, Input::Pointer(true));
        assert_eq!(desk.hide().len(), 1, "it is looked at again");
        assert_eq!(desk.control.form(), FloatForm::Card);
        let (mut control, later) = (Desk::listening(None), LONGEST);
        control.after(10, press());
        control.heard("Hello");
        control.inserted(Outcome::Copied(NotTyped::NoTextField));
        control.after(10, Input::Pointer(true));
        let (id, timer) = (1, Timer::Hide);
        let wait = u64::try_from(later.as_millis()).unwrap();
        control.after(wait, Input::Due { id, timer });
        assert_ne!(
            control.control.form(),
            FloatForm::Card,
            "a pointer left there"
        );
        desk.after(10, Input::Pointer(false));
        desk.hide();
        assert_ne!(desk.control.form(), FloatForm::Card);
    }

    #[test]
    fn keep_shows_the_text_after_typing() {
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Keep);
        desk.after(10, press());
        desk.heard("Hello");
        desk.inserted(Outcome::Typed);
        assert_eq!(desk.control.form(), FloatForm::Card);
    }

    #[test]
    fn silence_closes_without_a_word() {
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Ended(None));
        assert!(desk.heard("  ").is_empty());
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
    }

    #[test]
    fn a_lost_microphone_loses_no_words() {
        let lost = || AppError::new(ErrorCode::DeviceUnavailable, "The microphone is gone.");
        let mut desk = Desk::listening(None);
        assert!(desk.after(10, Input::Ended(Some(lost()))) == vec![Effect::Finish { id: 1 }]);
        assert!(matches!(
            &desk.heard("Half a sentence")[..],
            [Effect::Insert {
                instead: Some(NotTyped::Interrupted),
                ..
            }]
        ));
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Ended(Some(lost())));
        desk.heard("");
        assert!(matches!(
            desk.control.shown(),
            DictationStatus::Failed { .. }
        ));
    }

    #[test]
    fn a_locked_screen_types_nothing() {
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Locked);
        assert!(matches!(
            &desk.heard("Hello")[..],
            [Effect::Insert {
                instead: Some(NotTyped::Locked),
                ..
            }]
        ));
    }

    #[test]
    fn our_own_window_shows_its_own_dictation() {
        let mut desk = Desk::listening(Some("main"));
        assert_eq!(desk.control.form(), FloatForm::Rest);
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
        assert_eq!(desk.control.own().unwrap().0, "main");
        // Ended from the control or with the key all the same.
        desk.after(10, press());
        assert!(
            matches!(&desk.heard("Hi")[..], [Effect::Insert { own: Some(own), .. }] if own == "main")
        );
    }

    #[test]
    fn a_slow_model_is_mentioned_until_it_is_ready() {
        let waits = |c: &Control| {
            matches!(
                c.shown(),
                DictationStatus::Listening {
                    waiting_for_model: true,
                    ..
                }
            )
        };
        let mut desk = Desk::new();
        desk.after(0, press());
        let timer = Timer::SlowModel;
        desk.after(2000, Input::Due { id: 1, timer });
        desk.after(10, Input::Hearing);
        assert!(waits(&desk.control));
        desk.after(10, Input::ModelReady);
        assert!(!waits(&desk.control));
    }

    #[test]
    fn the_buttons_open_under_the_pointer_and_close_after_it() {
        let mut desk = Desk::new();
        desk.after(0, Input::Pointer(true));
        assert_eq!(desk.control.form(), FloatForm::Open);
        desk.after(10, Input::Pointer(false));
        assert_eq!(desk.control.form(), FloatForm::Open);
        // Back again before it closed: the first timer must not close it.
        desk.after(10, Input::Pointer(true));
        let timer = Timer::Shrink;
        desk.after(400, Input::Due { id: 1, timer });
        assert_eq!(desk.control.form(), FloatForm::Open);
        desk.after(10, Input::Pointer(false));
        desk.after(400, Input::Due { id: 2, timer });
        assert_eq!(desk.control.form(), FloatForm::Rest);
    }

    #[test]
    fn dragging_does_not_end_a_dictation() {
        let mut desk = Desk::listening(None);
        desk.after(10, Input::DragStart);
        assert_eq!(desk.control.form(), FloatForm::Dragged);
        desk.after(10, Input::DragEnd);
        assert_eq!(desk.control.form(), FloatForm::Live);
    }

    #[test]
    fn send_is_passed_on_only_where_it_can_be_meant() {
        let heard = |own: Option<&str>, text: &str, trouble: Option<Input>| {
            let mut desk = Desk::listening(own);
            desk.after(10, trouble.unwrap_or_else(press));
            let result = said(text, true);
            let effects = desk.after(10, Input::Text { id: 1, result });
            let send = match &effects[..] {
                [Effect::Insert { send, .. }] => Some(*send),
                _ => None,
            };
            (send, desk)
        };
        assert_eq!(heard(None, "See you", None).0, Some(true));
        let (send, mut desk) = heard(None, "", None);
        assert_eq!(send, Some(true), "for what is there already");
        desk.after(10, Input::Keep);
        desk.inserted(Outcome::Typed);
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
        assert_eq!(heard(Some("main"), "See you", None).0, Some(false));
        assert_eq!(heard(Some("main"), "", None).0, None);
        assert_eq!(heard(None, "See you", Some(Input::Locked)).0, Some(false));
        assert_eq!(heard(None, "", Some(Input::Locked)).0, None);
    }

    #[test]
    fn a_rewrite_begins_and_ends_like_a_dictation() {
        let mut desk = Desk::new();
        let start = desk.after(0, Input::Rewrite);
        assert!(matches!(
            start[0],
            Effect::Start {
                rewrites: true,
                own: None,
                ..
            }
        ));
        desk.after(10, Input::Hearing);
        assert!(desk.control.rewrites());
        assert!(desk.after(900, Input::Rewrite) == vec![Effect::Finish { id: 1 }]);
        let error = AppError::new(ErrorCode::InvalidInput, "Not like that.");
        let result = Err(error);
        assert_eq!(desk.after(10, Input::Text { id: 1, result }).len(), 1);
        assert_eq!(desk.control.form(), FloatForm::Card);
        desk.after(10, press());
        assert!(!desk.control.rewrites(), "the next one is a dictation");
    }

    #[test]
    fn the_last_text_is_typed_again_or_its_loss_is_told() {
        let mut desk = Desk::new();
        let again = |text: Option<&str>| Input::Again {
            own: None,
            text: text.map(|t| Zeroizing::new(t.to_owned())),
        };
        let insert = desk.after(0, again(Some("Hello")));
        assert!(
            matches!(&insert[..], [Effect::Insert { text, send: false, .. }] if **text == "Hello")
        );
        desk.inserted(Outcome::Kept(NotTyped::PasswordField));
        assert_eq!(desk.control.form(), FloatForm::Card);
        desk.after(10, again(None));
        let shown = desk.control.shown();
        assert!(matches!(
            shown,
            DictationStatus::Failed { again: false, .. }
        ));
        let mut busy = Desk::listening(None);
        assert!(busy.after(10, again(Some("Hello"))).is_empty());
        assert!(busy.control.is_listening());
    }

    #[test]
    fn esc_types_nothing_and_loses_nothing() {
        let escaped = Some(NotTyped::Escaped);
        let mut desk = Desk::listening(None);
        assert!(desk.after(900, Input::Escape) == vec![Effect::Finish { id: 1 }]);
        assert!(desk.after(10, Input::Escape).is_empty(), "twice by habit");
        assert!(desk.control.is_busy());
        let insert = desk.heard("A long thought");
        assert!(matches!(
            &insert[..],
            [Effect::Insert { text, instead, send: false, .. }]
                if **text == "A long thought" && *instead == escaped
        ));
        desk.inserted(Outcome::Kept(NotTyped::Escaped));
        let shown = desk.control.shown();
        assert!(matches!(
            shown,
            DictationStatus::Card { copied: false, why, .. } if why == escaped
        ));
        assert!(desk.control.shows_escaped());
        // Esc again closes the card, and so does its time.
        assert!(desk.after(500, Input::Escape).is_empty());
        assert_eq!(desk.control.shown(), DictationStatus::Idle);

        // While the last words are read: they are not typed either.
        let mut desk = Desk::listening(None);
        desk.after(10, press());
        assert!(desk.after(10, Input::Escape).is_empty());
        assert!(matches!(
            &desk.heard("Hello")[..],
            [Effect::Insert { instead, .. }] if *instead == escaped
        ));
        desk.inserted(Outcome::Kept(NotTyped::Escaped));
        desk.hide();
        assert_eq!(desk.control.shown(), DictationStatus::Idle);

        // Nothing was said, so nothing is shown. "Send it" sends nothing.
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Escape);
        assert!(desk.heard(" ").is_empty());
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Escape);
        let result = said("Hello", true);
        let insert = desk.after(10, Input::Text { id: 1, result });
        assert!(matches!(&insert[..], [Effect::Insert { send: false, .. }]));
    }

    #[test]
    fn the_button_still_throws_a_dictation_away() {
        let mut desk = Desk::listening(None);
        assert!(desk.after(10, Input::Cancel) == vec![Effect::Cancel]);
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
        // After Esc too, while it is still being written.
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Escape);
        assert!(desk.after(10, Input::Cancel) == vec![Effect::Cancel]);
        assert!(desk.heard("gone").is_empty());
        assert_eq!(desk.control.shown(), DictationStatus::Idle);
        // What is said about a selected text is no dictation to keep.
        let mut desk = Desk::new();
        desk.after(0, Input::Rewrite);
        assert!(desk.after(10, Input::Escape) == vec![Effect::Cancel]);
    }

    #[test]
    fn a_dictation_right_after_esc_is_not_mixed_with_the_one_before() {
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Escape);
        // The next one begins at once, and is the one that is typed.
        let begun = desk.after(10, press());
        assert!(matches!(&begun[..], [Effect::Start { id: 2, .. }, _]));
        assert!(desk.control.has_left());
        desk.after(10, Input::Hearing);
        let result = said("the first", false);
        let kept = desk.after(10, Input::Text { id: 1, result });
        assert!(matches!(
            &kept[..],
            [Effect::Remember { id: 1, text, .. }] if **text == "the first"
        ));
        assert!(!desk.control.has_left());
        assert!(desk.control.is_listening(), "the second goes on");
        desk.after(10, press());
        let typed = desk.heard("the second");
        assert!(matches!(
            &typed[..],
            [Effect::Insert { id: 2, text, instead: None, .. }] if **text == "the second"
        ));
        // A held key listens for the second one as for any.
        let mut desk = Desk::listening(None);
        desk.after(10, Input::Escape);
        desk.after(10, Input::KeyDown);
        desk.after(10, Input::Hearing);
        assert!(desk.after(800, Input::KeyUp) == vec![Effect::Finish { id: 2 }]);
        // Silence of the first is not remembered.
        let result = said(" ", false);
        assert!(desk.after(10, Input::Text { id: 1, result }).is_empty());
    }
}
