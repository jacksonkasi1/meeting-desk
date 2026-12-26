//! Checks what a person types in other apps, if they turned that on.
//!
//! Nothing runs while it is off. While it is on, a counter of macOS says
//! twice a second whether anything was pressed: one cheap question, and no
//! text is read. Only after a pause in typing is the field with the cursor
//! read, checked by macOS and marked. The marks go at the next key, scroll or
//! click, because the text may then stand elsewhere.

use super::field::{self, Read};
use super::found::{worth_showing, Found};
use super::marks::{self, Entry};
use super::plan::{plan, Shown};
use super::spell;
use crate::float::place::Rect;
use crate::float::typing::{self, Presses};
use crate::float::{access, apps, card, clipboard, on_main, target};
use crate::state::App;
use md_types::*;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use zeroize::Zeroizing;

/// How often the counter is asked while nothing is shown.
const IDLE: Duration = Duration::from_millis(500);
/// While a person types, and while marks are shown.
const BUSY: Duration = Duration::from_millis(200);
/// Without a key for this long, the text is read.
const PAUSE: Duration = Duration::from_millis(900);
/// How often the marks are compared with where the text is now.
const LOOKS: u32 = 5;
/// Without Accessibility: how often macOS is asked whether that has changed.
const WAITING: Duration = Duration::from_secs(5);
/// All the answers about places may take this long together.
const PLACES: Duration = Duration::from_millis(600);
/// Words dismissed since the app was opened.
const DISMISSED: usize = 200;

pub enum Msg {
    Settings,
    /// What a person chose in the menu of a mistake.
    Pick(usize, Choice),
    MenuClosed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Fix(usize),
    Know,
    Dismiss,
}

/// The one way to the thread below. Set once at the start; the menus of the
/// marks, which macOS calls on the main thread, have no other way to reach it.
static TO: OnceLock<Mutex<Sender<Msg>>> = OnceLock::new();

pub fn tell(msg: Msg) {
    if let Some(to) = TO.get() {
        let _ = to.lock().unwrap_or_else(PoisonError::into_inner).send(msg);
    }
}

pub fn start(app: &AppHandle) {
    let (to, from) = channel();
    if TO.set(Mutex::new(to)).is_err() {
        return;
    }
    let app = app.clone();
    let started = std::thread::Builder::new()
        .name("typing-check".into())
        .spawn(move || {
            let mut watch = Watch::new(app);
            loop {
                let msg = match watch.patience() {
                    Some(patience) => match from.recv_timeout(patience) {
                        Ok(msg) => Some(msg),
                        Err(RecvTimeoutError::Timeout) => None,
                        Err(RecvTimeoutError::Disconnected) => return,
                    },
                    // Off: nothing happens until the settings change.
                    None => match from.recv() {
                        Ok(msg) => Some(msg),
                        Err(_) => return,
                    },
                };
                match msg {
                    Some(Msg::Settings) => watch.reload(),
                    Some(Msg::Pick(mistake, choice)) => watch.pick(mistake, choice),
                    Some(Msg::MenuClosed) => watch.seen = Presses::now(),
                    None => watch.tick(),
                }
            }
        });
    if started.is_err() {
        log::warn!("the check of typing could not start");
    }
    tell(Msg::Settings);
}

/// What is marked now.
struct Marked {
    read: Read,
    found: Vec<Found>,
    /// Where the first one was, to notice that the text has moved.
    first: Option<(usize, Rect)>,
    looks: u32,
}

enum State {
    /// Nothing was pressed since the last look.
    Quiet,
    /// Something was pressed then; a pause is waited for.
    Typing(Instant),
    Marked(Box<Marked>),
}

struct Watch {
    app: AppHandle,
    check: TypingCheck,
    allowed: bool,
    seen: Presses,
    state: State,
    dismissed: Vec<String>,
}

impl Watch {
    fn new(app: AppHandle) -> Self {
        Self {
            app,
            check: TypingCheck::default(),
            allowed: false,
            seen: Presses::now(),
            state: State::Quiet,
            dismissed: vec![],
        }
    }

    /// None while it is off.
    fn patience(&self) -> Option<Duration> {
        match (&self.state, self.check.on, self.allowed) {
            (_, false, _) => None,
            (_, true, false) => Some(WAITING),
            (State::Quiet, ..) => Some(IDLE),
            _ => Some(BUSY),
        }
    }

    fn reload(&mut self) {
        let settings = self.app.state::<App>().engine.store.settings();
        self.check = settings.map(|s| s.typing_check).unwrap_or_default();
        self.allowed = access::allowed();
        self.clear();
        // What is in the field now is looked at, with the new words known.
        self.seen = Presses::now();
        self.state = match self.check.on {
            true => State::Typing(Instant::now()),
            false => State::Quiet,
        };
    }

    fn clear(&mut self) {
        if matches!(self.state, State::Marked(_)) {
            on_main(&self.app, |_| marks::clear());
        }
        self.state = State::Quiet;
    }

    fn tick(&mut self) {
        if !self.allowed {
            self.allowed = access::allowed();
            return;
        }
        if marks::MENU_OPEN.load(Ordering::SeqCst) {
            return;
        }
        let now = Presses::now();
        let (typed, clicked) = now.since(&self.seen);
        self.seen = now;
        if typed || clicked {
            // A click may have been on one of our marks, whose menu opens now.
            if clicked && !typed && matches!(self.state, State::Marked(_)) {
                std::thread::sleep(Duration::from_millis(80));
                if marks::MENU_OPEN.load(Ordering::SeqCst) {
                    return;
                }
            }
            self.clear();
            self.state = State::Typing(Instant::now());
            return;
        }
        match &mut self.state {
            State::Quiet => {}
            State::Typing(since) => {
                if since.elapsed() >= PAUSE {
                    self.look();
                }
            }
            State::Marked(marked) => {
                marked.looks += 1;
                if marked.looks % LOOKS == 0 && !marked.is_still() {
                    self.clear();
                    self.state = State::Typing(Instant::now());
                }
            }
        }
    }

    /// Reads the field with the cursor and marks its mistakes.
    fn look(&mut self) {
        self.state = State::Quiet;
        let Some((read, found)) = self.read() else {
            return;
        };
        if found.is_empty() {
            return;
        }
        let began = Instant::now();
        let places: Vec<Option<Rect>> = found
            .iter()
            .map(|one| {
                (began.elapsed() < PLACES)
                    .then(|| read.place(one))
                    .flatten()
            })
            .collect();
        let shown = plan(read.frame(), &places);
        if shown == Shown::Nothing {
            return;
        }
        let entries = found
            .iter()
            .map(|one| Entry {
                kind: one.kind,
                word: one.word.clone(),
                suggestions: one.suggestions.clone(),
                note: one.note.clone(),
            })
            .collect();
        let first = places
            .iter()
            .enumerate()
            .find_map(|(n, p)| Some((n, (*p)?)));
        // Typed on meanwhile: the places are old already.
        if Presses::now() != self.seen || !read.is_there() {
            self.state = State::Typing(Instant::now());
            return;
        }
        on_main(&self.app, move |_| marks::draw(&shown, entries));
        self.state = State::Marked(Box::new(Marked {
            read,
            found,
            first,
            looks: 0,
        }));
    }

    fn read(&self) -> Option<(Read, Vec<Found>)> {
        let front = target::now(&self.app).filter(|t| !t.is_own())?;
        let kind = apps::kind(front.app(&self.app).id.as_deref());
        if kind != apps::Kind::Ordinary {
            return None;
        }
        let read = field::read(front.pid())?;
        if read.text.trim().is_empty() {
            return None;
        }
        let settings = self.app.state::<App>().engine.store.settings().ok()?;
        let grammar = self.check.grammar;
        let text = read.text.clone();
        let found = on_main(&self.app, move |_| spell::mistakes(&text, grammar))?;
        let known = card::known(&settings, &self.dismissed);
        let mut found = worth_showing(&read.text, found, &known);
        // A word cut in two by the edge of what was read is no mistake.
        let length = read.text.encode_utf16().count();
        found.retain(|one| !(read.cut.0 && one.from == 0) && !(read.cut.1 && one.end() >= length));
        Some((read, found))
    }

    fn pick(&mut self, mistake: usize, choice: Choice) {
        let State::Marked(marked) = std::mem::replace(&mut self.state, State::Quiet) else {
            return;
        };
        on_main(&self.app, |_| marks::clear());
        let Some(found) = marked.found.get(mistake) else {
            return;
        };
        match choice {
            Choice::Fix(n) => {
                if let Some(new) = found.suggestions.get(n) {
                    self.fix(&marked.read, found, new);
                }
            }
            Choice::Know => {
                let store = &self.app.state::<App>().engine.store;
                let word = Zeroizing::new(found.word.clone());
                let added = store.change_settings(|s| {
                    s.typing_check.add(&word);
                });
                match added {
                    Ok(settings) => {
                        self.check = settings.typing_check;
                        let _ = self.app.emit("settings-changed", ());
                    }
                    Err(e) => log::warn!("a word could not be added: {:?}", e.code),
                }
            }
            Choice::Dismiss => {
                if self.dismissed.len() >= DISMISSED {
                    self.dismissed.remove(0);
                }
                self.dismissed.push(found.word.clone());
            }
        }
        // The rest is marked again, where it stands now.
        self.seen = Presses::now();
        self.state = State::Typing(Instant::now());
    }

    fn fix(&self, read: &Read, found: &Found, new: &str) {
        let pid = read.pid();
        let app = &self.app;
        let in_front = || target::now(app).is_some_and(|t| t.pid() == pid);
        let replaced = read.replace(found, new, |text| {
            in_front() && typing::type_text(text, in_front)
        });
        if !replaced {
            // Not lost: it can be pasted by hand.
            clipboard::write(new);
            let message = "The word could not be replaced in this app.";
            let error = AppError::new(ErrorCode::InvalidState, message)
                .with_action("The right word is copied. Select the wrong one and press ⌘V.");
            let _ = self.app.emit("notice", error);
        }
    }
}

impl Marked {
    /// The same field has the cursor and its text stands where it stood.
    fn is_still(&self) -> bool {
        self.read.is_there()
            && self.first.is_none_or(|(n, place)| {
                self.found.get(n).and_then(|one| self.read.place(one)) == Some(place)
            })
    }
}
