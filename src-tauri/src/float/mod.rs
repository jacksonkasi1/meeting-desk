//! The floating control and dictation into any app. See docs/floating.md.
//!
//! One thread owns the state and never waits for a person or a model. macOS's
//! windows and keys are touched on the main thread, which never waits for this
//! one.

mod access;
pub mod apps;
pub mod card;
pub mod check;
mod clipboard;
mod control;
mod hotkey;
mod keys;
mod layout;
mod learn;
mod modifier;
mod mouse;
mod offer;
mod panel;
mod place;
mod session;
mod sound;
mod target;
mod timing;
mod typing;
mod voice;
pub mod windows;

use crate::{platform, state::App};
use control::{Control, Effect, Input, Outcome, Timer};
use md_audio::{mic_permission, request_mic_permission};
use md_engine::{Change, Dictated, DictationEvent};
use md_types::*;
use offer::Offer;
#[cfg(feature = "dev-harness")]
pub use panel::pretend;
use sound::Sound;
use std::collections::{HashSet, VecDeque};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::{AppHandle, Emitter, Manager};
use typing::Start;
use zeroize::Zeroizing;

/// Most of our own sound at the start.
const START_SOUND: Duration = Duration::from_millis(350);
/// How often a dragged control follows the pointer.
const FRAME: Duration = Duration::from_millis(16);
/// How often it looks whether the pointer is still there: macOS does not
/// always say that it left, such as while a menu is open.
const LOOK: Duration = Duration::from_millis(200);
/// The page's own animation is over by then, even if it says nothing.
const SHRUNK: Duration = Duration::from_millis(250);
/// How long the last text can be copied again.
const REMEMBER: Duration = Duration::from_secs(10 * 60);
/// Before the circle is shown. A text that is there sooner needs none.
const QUICK: Duration = Duration::from_millis(120);
/// The menu is closing.
const MENU: Duration = Duration::from_millis(80);
/// What the page gets of a long dictation.
const TAIL: usize = 400;
/// Of how many dictations the app is remembered until their text is there.
const FINISHED: usize = 4;

pub enum Msg {
    Control(Input),
    Key(u32, bool),
    Pointer(Option<(f64, f64)>),
    Dictation(DictationEvent),
    Recording(Option<FloatRecording>),
    /// A question about a call in another app.
    Call(Option<CallNotice>),
    Press(FloatAction),
    Settled(FloatForm),
    Height(f64),
    Drag,
    Copy,
    Paste,
    /// Type the last dictation again.
    PasteLast,
    /// A person corrected this word right after it was typed.
    Corrected(Change),
    /// The same in one of our own texts, with everything that is changed now.
    CorrectedHere(Vec<Change>),
    /// What came of looking for a corrected word.
    Looked(CorrectionLook),
    Learn(LearnAnswer),
    /// Another app, Space or display.
    Moved,
    Settings,
    Pause(bool),
    /// Answered once the shortcuts are watched.
    Shortcuts(Sender<Vec<ShortcutInfo>>),
}

/// The handle everything else holds.
#[derive(Clone)]
pub struct Float {
    to: Sender<Msg>,
    shared: Arc<Shared>,
}

struct Shared {
    from: Mutex<Option<Receiver<Msg>>>,
    status: Mutex<FloatStatus>,
    /// Our windows in which a text field has the cursor.
    fields: Mutex<HashSet<String>>,
    /// The last text typed into another app, for Undo in the menu.
    typed: Mutex<Option<target::Typed>>,
    /// What was dictated last, in memory only and only for a while.
    last: Mutex<Option<Zeroizing<String>>>,
    /// Another number ends every look at a text field.
    watching: AtomicU32,
    /// How long the steps of the last dictations took.
    times: Mutex<VecDeque<DictationTimes>>,
    /// While it is there, the Mac plays nothing.
    hush: Mutex<Option<md_audio::Hush>>,
    /// What was saved from corrections of the last dictation, by the words
    /// that were corrected. A few pairs, until the next dictation.
    learned: Mutex<Vec<(String, DictionaryWord)>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Float {
    fn default() -> Self {
        let (to, from) = channel();
        Self {
            to,
            shared: Arc::new(Shared {
                from: Mutex::new(Some(from)),
                status: Mutex::new(FloatStatus {
                    form: FloatForm::Rest,
                    place: FloatPlace::Bottom,
                    dictation: DictationStatus::Idle,
                    rewrites: false,
                    voice: None,
                    learn: None,
                    recording: None,
                    call: None,
                    shortcuts: vec![],
                }),
                fields: Mutex::default(),
                typed: Mutex::default(),
                last: Mutex::default(),
                watching: AtomicU32::default(),
                times: Mutex::default(),
                hush: Mutex::default(),
                learned: Mutex::default(),
            }),
        }
    }
}

impl Float {
    /// On the main thread, once the app's state is there.
    pub fn start(&self, app: &AppHandle) {
        let Some(from) = lock(&self.shared.from).take() else {
            return;
        };
        session::watch(self);
        hotkey::listen(self.to.clone(), Msg::Key);
        check::start(app);
        let desk = Desk::new(app.clone(), self.clone());
        let started = std::thread::Builder::new()
            .name("floating-control".into())
            .spawn(move || desk.run(&from));
        if started.is_err() {
            log::warn!("the floating control could not start");
        }
    }

    pub fn send(&self, msg: Msg) {
        // Fails only while the app quits.
        let _ = self.to.send(msg);
    }

    pub fn status(&self) -> FloatStatus {
        lock(&self.shared.status).clone()
    }

    pub fn recording(&self, status: Option<&RecordingStatus>) {
        let recording = status.map(|s| FloatRecording {
            phase: s.phase,
            elapsed_s: u32::try_from(s.elapsed_ms / 1000).unwrap_or(0),
        });
        self.send(Msg::Recording(recording));
    }

    /// Whether the cursor of this window of ours is in a text field.
    pub fn set_field(&self, window: &str, has: bool) {
        let mut fields = lock(&self.shared.fields);
        if has {
            fields.insert(window.to_owned());
        } else {
            fields.remove(window);
        }
    }

    /// From a button in one of our own windows.
    pub fn press_here(&self, window: &str) {
        let own = Some(window.to_owned());
        self.send(Msg::Control(Input::Press { own }));
    }

    /// The newest first.
    /// A deleted dictation is not pasted again from memory either.
    pub fn forget_last(&self) {
        *lock(&self.shared.last) = None;
    }

    pub fn times(&self) -> Vec<DictationTimes> {
        lock(&self.shared.times).iter().cloned().collect()
    }

    /// What a person made of words dictated into one of our own texts. Whether
    /// a word of it is offered.
    pub fn corrected(&self, app: &AppHandle, before: &str, after: &str) -> bool {
        let words = voice::to_learn(app, self, before, after);
        let found = !words.is_empty();
        let look = match found {
            true => CorrectionLook::Offered,
            false => CorrectionLook::NoWord,
        };
        self.send(Msg::CorrectedHere(words));
        self.send(Msg::Looked(look));
        found
    }

    /// Nobody looks at a text field any more.
    fn end_watching(&self) -> u32 {
        self.shared.watching.fetch_add(1, Ordering::SeqCst) + 1
    }

    fn is_watching(&self, number: u32) -> bool {
        self.shared.watching.load(Ordering::SeqCst) == number
    }

    pub fn control(&self, action: Action) {
        self.send(match action {
            Action::Cancel => Msg::Control(Input::Cancel),
            Action::Escape => Msg::Control(Input::Escape),
            Action::Keep => Msg::Control(Input::Keep),
            Action::Dismiss => Msg::Control(Input::Dismiss),
            Action::Copy => Msg::Copy,
            Action::Paste => Msg::Paste,
        });
    }

    /// The shortcuts as they are watched now. Blocks for a moment.
    pub fn shortcuts(&self) -> Vec<ShortcutInfo> {
        let (to, from) = channel();
        self.send(Msg::Shortcuts(to));
        from.recv_timeout(Duration::from_secs(2))
            .unwrap_or_default()
    }
}

pub enum Action {
    Cancel,
    Escape,
    Keep,
    Dismiss,
    Copy,
    Paste,
}

pub fn accessibility(app: &AppHandle) -> Result<AccessibilityState> {
    let settings = app.state::<App>().engine.store.settings()?;
    Ok(AccessibilityState {
        allowed: access::allowed(),
        was_allowed: settings.floating.accessibility_was_allowed,
    })
}

/// Only when a person asks for it.
pub fn request_accessibility(app: &AppHandle) {
    access::forget(&app.config().identifier);
    on_main(app, |_| access::request());
}

pub fn help(app: &AppHandle, help: DictationHelp) -> Result<()> {
    match help {
        DictationHelp::AllowMicrophone => platform::open_microphone_settings()?,
        DictationHelp::ChooseModel => windows::open_main(app, Some("models")),
        DictationHelp::AllowTyping => request_accessibility(app),
    }
    Ok(())
}

/// The menu of the control, or of its Notetaker button. On the main thread.
/// "pause", "stop" and "open" are handled with the menu bar's.
pub fn menu(app: &AppHandle, action: Option<FloatAction>) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(panel::LABEL) else {
        return Ok(());
    };
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::new(app)?;
    let typed = *lock(&app.state::<App>().float.shared.typed);
    if typed.is_some_and(|typed| typed.can_undo()) {
        menu.append(&item(UNDO, "Undo Dictation")?)?;
    }
    if last_text(app).is_some() {
        menu.append(&item(PASTE_LAST, "Paste Last Dictation")?)?;
        menu.append(&item(COPY_LAST, "Copy Last Dictation")?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    // The app in front keeps its selection while this menu is open.
    if access::allowed() {
        menu.append(&item(IMPROVE, "Improve Selected Text")?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let phase = app
        .state::<App>()
        .engine
        .recording_status()
        .map(|status| status.phase);
    if let (Some(FloatAction::Notetaker), Some(phase)) = (action, phase) {
        let paused = phase == RecordingPhase::Paused;
        menu.append(&item("pause", if paused { "Resume" } else { "Pause" })?)?;
        menu.append(&item("stop", "Stop Recording")?)?;
        menu.append(&PredefinedMenuItem::separator(app)?)?;
    }
    let sends = app.state::<App>().engine.store.settings();
    let sends = sends.is_ok_and(|s| s.writing.auto_send);
    let text = "Send Automatically";
    menu.append(&CheckMenuItem::with_id(
        app,
        AUTO_SEND,
        text,
        true,
        sends,
        None::<&str>,
    )?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item("open", "Open Meeting Desk")?)?;
    menu.append(&item(SETTINGS, "Settings…")?)?;
    menu.append(&PredefinedMenuItem::separator(app)?)?;
    menu.append(&item(HIDE, "Hide Floating Button")?)?;
    window.popup_menu(&menu)
}

const SETTINGS: &str = "float-settings";
const AUTO_SEND: &str = "float-auto-send";
const HIDE: &str = "float-hide";
const UNDO: &str = "float-undo";
const COPY_LAST: &str = "float-copy-last";
const PASTE_LAST: &str = "float-paste-last";
const IMPROVE: &str = "float-improve";

pub fn on_menu(app: &AppHandle, id: &str) {
    match id {
        UNDO => {
            let Some(typed) = lock(&app.state::<App>().float.shared.typed).take() else {
                return;
            };
            let app = app.clone();
            std::thread::spawn(move || target::undo(&app, typed));
        }
        COPY_LAST => {
            if let Some(text) = last_text(app) {
                clipboard::write(&text);
            }
        }
        PASTE_LAST => {
            let float = app.state::<App>().float.clone();
            std::thread::spawn(move || {
                std::thread::sleep(MENU);
                float.send(Msg::PasteLast);
            });
        }
        IMPROVE => {
            let app = app.clone();
            std::thread::spawn(move || {
                std::thread::sleep(MENU);
                card::open(&app);
            });
        }
        AUTO_SEND => {
            let app = app.clone();
            std::thread::spawn(move || {
                let store = &app.state::<App>().engine.store;
                let turn = |s: &mut Settings| s.writing.auto_send = !s.writing.auto_send;
                if store.change_settings(turn).is_ok() {
                    let _ = app.emit("settings-changed", ());
                }
            });
        }
        SETTINGS => windows::open_main(app, Some("settings/dictation")),
        HIDE => {
            let app = app.clone();
            std::thread::spawn(move || {
                if change(&app, |f| f.show = false).is_ok() {
                    app.state::<App>().float.send(Msg::Settings);
                }
            });
        }
        _ => {}
    }
}

/// Lets the Mac be heard again. Also when the app quits.
pub fn end_hush(app: &AppHandle) {
    drop(lock(&app.state::<App>().float.shared.hush).take());
}

/// Runs it there and waits. Never call this on the main thread while holding
/// something that this module's own thread needs.
pub fn on_main<T: Send + 'static>(
    app: &AppHandle,
    f: impl FnOnce(&AppHandle) -> T + Send + 'static,
) -> Option<T> {
    let (to, from) = channel();
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = to.send(f(&handle));
    })
    .ok()?;
    from.recv().ok()
}

/// What Paste Last Dictation types: the one in memory, and when that is gone,
/// as after the app was opened again, the newest of the history.
fn last_text(app: &AppHandle) -> Option<Zeroizing<String>> {
    let state = app.state::<App>();
    let remembered = lock(&state.float.shared.last).clone();
    remembered.or_else(|| state.engine.last_dictation())
}

/// Tells the page of the dictations that there is one more, or fewer.
pub fn dictations_changed(app: &AppHandle) {
    let _ = app.emit("dictations-changed", ());
}

/// Changes one of the control's own settings.
pub fn change(app: &AppHandle, f: impl Fn(&mut FloatingSettings)) -> Result<()> {
    let store = &app.state::<App>().engine.store;
    store.change_settings(|settings| f(&mut settings.floating))?;
    let _ = app.emit("settings-changed", ());
    Ok(())
}

/// Work on the engine in the order it was asked for.
enum Task {
    Start {
        id: u32,
        live_words: bool,
        /// What is said is what to do with the selected text.
        rewrites: bool,
    },
    Finish {
        id: u32,
        /// The bundle id of the app it is for.
        app: Option<String>,
        /// To be changed by what was said.
        selected: Option<Zeroizing<String>>,
    },
    Cancel,
}

fn tasks(app: AppHandle, float: Float) -> Sender<Task> {
    let (to, from) = channel();
    let started = std::thread::Builder::new()
        .name("dictation".into())
        .spawn(move || {
            for task in from {
                let engine = &app.state::<App>().engine;
                match task {
                    Task::Start {
                        id,
                        live_words,
                        rewrites,
                    } => begin(&app, &float, id, live_words, rewrites),
                    Task::Finish {
                        id,
                        app: front,
                        selected,
                    } => {
                        let began = Instant::now();
                        let result = match (test_words(), selected) {
                            (Some(words), _) => {
                                Ok(engine.written_as_heard(&words, front.as_deref()))
                            }
                            (_, Some(selected)) => engine.finish_change(&selected).map(only),
                            _ => engine.finish_dictation(front.as_deref()),
                        };
                        let took = began.elapsed().as_millis();
                        log::info!("a dictation was ready after {took} ms");
                        float.send(Msg::Control(Input::Text { id, result }));
                    }
                    Task::Cancel => engine.cancel_dictation(),
                }
            }
        });
    if started.is_err() {
        log::warn!("dictation could not start");
    }
    to
}

fn only(text: Zeroizing<String>) -> Dictated {
    Dictated {
        spoken: text.clone(),
        text,
        send: false,
    }
}

/// What a test says instead of a person, without a microphone or a model.
fn test_words() -> Option<String> {
    if cfg!(feature = "dev-harness") {
        std::env::var("MEETING_DESK_TEST_WORDS").ok()
    } else {
        None
    }
}

fn begin(app: &AppHandle, float: &Float, id: u32, live_words: bool, rewrites: bool) {
    if let Some(settled) = test_words() {
        let partial = String::new();
        float.send(Msg::Dictation(DictationEvent::Hearing));
        // Nobody says anything in the first moment.
        std::thread::sleep(Duration::from_millis(400));
        float.send(Msg::Dictation(DictationEvent::Level(0.5)));
        return float.send(Msg::Dictation(DictationEvent::Words {
            settled: settled.into(),
            partial: partial.into(),
        }));
    }
    // macOS asks at the first use, and that try records nothing.
    if mic_permission() == MicPermission::NotDetermined {
        request_mic_permission();
        return float.send(Msg::Control(Input::Cancel));
    }
    if mic_permission() == MicPermission::Denied {
        let message = "Meeting Desk may not use the microphone.";
        let error = AppError::new(ErrorCode::PermissionDenied, message);
        let help = Some(DictationHelp::AllowMicrophone);
        return float.send(Msg::Control(Input::Refused { id, error, help }));
    }
    let engine = &app.state::<App>().engine;
    if let Err(error) = engine.start_dictation(live_words, rewrites) {
        let help = match error.code {
            ErrorCode::PermissionDenied => Some(DictationHelp::AllowMicrophone),
            ErrorCode::ModelMissing => Some(DictationHelp::ChooseModel),
            _ => None,
        };
        float.send(Msg::Control(Input::Refused { id, error, help }));
    }
}

/// Everything the one thread owns.
struct Desk {
    app: AppHandle,
    float: Float,
    control: Control,
    settings: FloatingSettings,
    /// Who turns sound into words, if not this Mac.
    voice: Option<VoiceService>,
    tasks: Sender<Task>,
    timers: Vec<(Instant, u32, Timer)>,
    shortcuts: Vec<ShortcutInfo>,
    /// While a new shortcut is being chosen.
    paused: bool,
    allowed: bool,
    recording: Option<FloatRecording>,
    call: Option<CallNotice>,
    /// The offer to record a call is shown.
    offers: bool,
    target: Option<target::Target>,
    /// The app of the target.
    app_in_front: apps::Known,
    /// Our last text, if this dictation begins right behind it.
    before: Option<target::Before>,
    /// How the present dictation was begun.
    start: Start,
    timing: Option<timing::Timing>,
    /// What the present dictation changes.
    selected: Option<Zeroizing<String>>,
    /// When the bar becomes a circle.
    circle_at: Option<Instant>,
    learns: bool,
    /// The last text is typed once more.
    repeats: bool,
    offer: Option<Offer>,
    /// Corrected words that are asked about after that one. A few.
    waiting: VecDeque<Change>,
    /// Pairs that were offered since the app began, in small letters.
    offered: HashSet<(String, String)>,
    dragging: bool,
    /// Taken back when Esc ends the drag.
    height: f64,
    /// What the window has room for, which can be more than is shown.
    drawn: Option<FloatForm>,
    shrink: Option<Instant>,
    look: Option<Instant>,
    /// Our window that was told last of a dictation.
    told: Option<(String, DictationStatus)>,
    escape: bool,
    /// When to silence other sounds: after our own.
    hush_at: Option<Instant>,
    /// When the last text is forgotten.
    forget_at: Option<Instant>,
    /// The apps of the last dictations that were finished, by their number:
    /// one ended with Esc is kept after the next has begun.
    finished: VecDeque<(u32, Option<String>)>,
}

impl Desk {
    fn new(app: AppHandle, float: Float) -> Self {
        let tasks = tasks(app.clone(), float.clone());
        Self {
            app,
            float,
            control: Control::default(),
            settings: FloatingSettings::default(),
            voice: None,
            tasks,
            timers: vec![],
            shortcuts: vec![],
            paused: false,
            allowed: false,
            recording: None,
            call: None,
            offers: false,
            target: None,
            app_in_front: apps::Known::default(),
            before: None,
            start: Start::default(),
            timing: None,
            selected: None,
            circle_at: None,
            learns: false,
            repeats: false,
            offer: None,
            waiting: VecDeque::new(),
            offered: HashSet::new(),
            dragging: false,
            height: 0.0,
            drawn: None,
            shrink: None,
            look: None,
            told: None,
            escape: false,
            hush_at: None,
            forget_at: None,
            finished: VecDeque::new(),
        }
    }

    fn run(mut self, from: &Receiver<Msg>) {
        self.reload();
        self.publish();
        loop {
            let msg = match self.wait() {
                Some(wait) => from.recv_timeout(wait),
                None => from.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match msg {
                Ok(msg) => self.take(msg),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.due();
            self.look();
            self.hush();
            self.offer();
            self.publish();
        }
    }

    /// Until something is due. Nothing runs while the control is at rest.
    fn wait(&self) -> Option<Duration> {
        if self.dragging {
            return Some(FRAME);
        }
        let timers = self.timers.iter().map(|(at, ..)| *at);
        let next = timers
            .chain(self.shrink)
            .chain(self.look)
            .chain(self.hush_at)
            .chain(self.forget_at)
            .chain(self.circle_at)
            .chain(self.offer.as_ref().map(Offer::until))
            .min()?;
        Some(next.saturating_duration_since(Instant::now()))
    }

    fn due(&mut self) {
        let now = Instant::now();
        let mut ready = vec![];
        self.timers.retain(|&(at, id, timer)| {
            let is_due = at <= now;
            if is_due {
                ready.push((id, timer));
            }
            !is_due
        });
        for (id, timer) in ready {
            self.input(Input::Due { id, timer });
        }
        if self.circle_at.is_some_and(|at| at <= now) {
            // `form` shows it from now on.
            self.circle_at = None;
        }
        let inside = self.control.is_inside();
        if self.offer.as_mut().is_some_and(|o| o.is_over(inside, now)) {
            if self.offer.as_ref().is_some_and(Offer::saves_itself) {
                self.learn(LearnAnswer::Add);
            } else {
                self.next_offer();
            }
        }
        if self.forget_at.is_some_and(|at| at <= now) {
            self.forget();
        }
        if self.shrink.is_some_and(|at| at <= now) {
            self.draw();
        }
        if self.dragging {
            self.follow();
        }
    }

    fn forget(&mut self) {
        self.forget_at = None;
        *lock(&self.float.shared.last) = None;
    }

    /// Only while the pointer is thought to be on it.
    fn look(&mut self) {
        if !self.control.is_inside() {
            self.look = None;
            return;
        }
        let now = Instant::now();
        if self.look.is_some_and(|at| at > now) {
            return;
        }
        if self.look.is_some() && !panel::is_pointed() {
            self.look = None;
            return self.take(Msg::Pointer(None));
        }
        self.look = Some(now + LOOK);
    }

    fn take(&mut self, msg: Msg) {
        match msg {
            Msg::Control(Input::Press { own: None }) => {
                self.start = Start::Silent;
                self.press();
            }
            Msg::Control(input) => {
                self.time(&input);
                if matches!(input, Input::Locked) {
                    self.forget();
                    self.float.end_watching();
                    self.offer = None;
                    self.waiting.clear();
                }
                self.start = Start::Silent;
                self.input(input);
            }
            Msg::Key(id, down) => match keys::which(id) {
                Some(keys::Pressed::Escape) if down => self.escape(),
                Some(keys::Pressed::Action(FloatAction::Dictate)) => {
                    let mouse = matches!(self.settings.dictate, Some(Shortcut::Mouse { .. }));
                    self.start = if mouse { Start::Silent } else { Start::Key };
                    // It needs the same preparation as a press.
                    if down && !self.control.is_busy() {
                        self.input_with_own(|own| match own {
                            Some(_) => Input::Press { own },
                            None => Input::KeyDown,
                        });
                    } else {
                        self.input(if down { Input::KeyDown } else { Input::KeyUp });
                    }
                }
                Some(keys::Pressed::Action(FloatAction::PasteLast)) if down => self.paste_last(),
                Some(keys::Pressed::Action(FloatAction::Rewrite)) if down => self.rewrite(),
                Some(keys::Pressed::Action(FloatAction::Improve)) if down => card::open(&self.app),
                Some(keys::Pressed::Action(action)) if down => self.open(action),
                _ => {}
            },
            Msg::Pointer(at) => {
                self.input(Input::Pointer(at.is_some()));
                let at = at.map(|(x, y)| FloatPoint { x, y });
                let _ = self.app.emit_to(panel::LABEL, "float-pointer", at);
            }
            Msg::Dictation(event) => self.dictation(event),
            Msg::Recording(recording) => {
                let changed = self.recording.map(|r| r.phase) != recording.map(|r| r.phase);
                if changed || self.control.form() == FloatForm::Open {
                    self.recording = recording;
                }
            }
            Msg::Call(call) => self.call = call,
            Msg::Press(FloatAction::Dictate) => {
                self.start = Start::Click;
                self.press();
            }
            Msg::Press(FloatAction::Improve) => card::open(&self.app),
            Msg::Press(action) => self.open(action),
            Msg::Settled(form) => {
                if self.shrink.is_some() && form == self.form() {
                    self.draw();
                }
            }
            Msg::Height(height) => {
                if height.is_finite() && height != self.height {
                    self.height = height;
                    if matches!(self.form(), FloatForm::Live | FloatForm::Card) {
                        self.draw();
                    }
                }
            }
            Msg::Drag => {
                if !self.dragging {
                    self.dragging = true;
                    self.input(Input::DragStart);
                }
            }
            Msg::Copy => {
                if clipboard::write(self.control.text()) {
                    self.input(Input::Copied);
                }
            }
            Msg::Paste => self.paste(),
            Msg::PasteLast => self.paste_last(),
            Msg::Corrected(change) => self.offer_word(change),
            Msg::CorrectedHere(changes) => changes.into_iter().for_each(|c| self.offer_word(c)),
            Msg::Looked(look) => {
                if let Some(last) = lock(&self.float.shared.times).front_mut() {
                    // A later edit does not undo that one was offered.
                    if last.correction != Some(CorrectionLook::Offered) {
                        last.correction = Some(look);
                    }
                }
            }
            Msg::Learn(answer) => self.learn(answer),
            Msg::Moved => self.moved(),
            Msg::Settings => self.reload(),
            Msg::Pause(paused) => {
                self.paused = paused;
                self.watch_keys();
            }
            Msg::Shortcuts(to) => {
                self.reload();
                let _ = to.send(self.shortcuts.clone());
            }
        }
    }

    fn input(&mut self, input: Input) {
        for effect in self.control.handle(input, Instant::now()) {
            self.act(effect);
        }
        // After a failure nobody needs the selected text any more.
        if !self.control.is_busy() {
            self.selected = None;
        }
    }

    fn time(&mut self, input: &Input) {
        let now = Instant::now();
        match input {
            Input::Text { result: Ok(_), .. } => {
                if let Some(timing) = &mut self.timing {
                    timing.written(now);
                }
            }
            Input::Inserted { .. } => {
                let times = self.timing.take().and_then(|t| t.inserted(now));
                if let Some(times) = times {
                    timing::keep(&mut lock(&self.float.shared.times), times);
                }
            }
            _ => {}
        }
    }

    fn press(&mut self) {
        if self.control.is_busy() {
            self.input(Input::Press { own: None });
        } else {
            self.input_with_own(|own| Input::Press { own });
        }
    }

    /// Text for a field of ours is handed over directly, which needs no
    /// permission.
    fn input_with_own(&mut self, input: impl FnOnce(Option<String>) -> Input) {
        let fields = lock(&self.float.shared.fields).clone();
        let own = fields.into_iter().find(|label| {
            let window = self.app.get_webview_window(label);
            window.is_some_and(|w| w.is_focused().unwrap_or(false))
        });
        self.input(input(own));
    }

    fn act(&mut self, effect: Effect) {
        match effect {
            Effect::Start { id, own, rewrites } => {
                self.timing = Some(timing::Timing::new(self.voice, Instant::now()));
                self.check_access();
                self.float.end_watching();
                self.save_offer();
                lock(&self.float.shared.learned).clear();
                self.repeats = false;
                let before = lock(&self.float.shared.typed).take();
                self.target = target::now(&self.app);
                self.before = before
                    .filter(|_| !rewrites)
                    .and_then(|typed| typed.before(self.target, self.start));
                self.app_in_front = match (&own, self.target) {
                    (None, Some(target)) => target.app(&self.app),
                    _ => apps::Known::default(),
                };
                if !rewrites {
                    self.selected = None;
                }
                if own.is_none() && self.target.is_some_and(target::Target::is_password) {
                    let error = AppError::new(ErrorCode::InvalidInput, "This is a password field.");
                    let help = None;
                    return self.input(Input::Refused { id, error, help });
                }
                if own.is_none() {
                    on_main(&self.app, |_| panel::choose_screen());
                }
                let live_words = self.settings.live_words;
                let start = Task::Start {
                    id,
                    live_words,
                    rewrites,
                };
                let _ = self.tasks.send(start);
            }
            Effect::Finish { id } => {
                if let Some(timing) = &mut self.timing {
                    timing.stopped(Instant::now());
                }
                self.hush_at = None;
                end_hush(&self.app);
                self.play(Sound::Stop);
                self.circle_at = Some(Instant::now() + QUICK);
                self.finished
                    .push_back((id, self.app_in_front.name.clone()));
                if self.finished.len() > FINISHED {
                    self.finished.pop_front();
                }
                let _ = self.tasks.send(Task::Finish {
                    id,
                    app: self.app_in_front.id.clone(),
                    selected: self.selected.clone(),
                });
            }
            Effect::Cancel => {
                self.timing = None;
                self.selected = None;
                // Now, for one that is being finished, and in turn, for one
                // that has not begun yet. One that was ended with Esc is still
                // being written for the history, so only the turn is taken.
                if !self.control.has_left() {
                    self.app.state::<App>().engine.cancel_dictation();
                }
                let _ = self.tasks.send(Task::Cancel);
            }
            Effect::Remember { id, text, spoken } => self.remember(id, text, spoken),
            Effect::Insert {
                id,
                own,
                text,
                spoken,
                send,
                instead,
            } => self.insert(id, own, Dictated { text, spoken, send }, instead),
            Effect::After { id, timer, wait } => {
                self.timers.push((Instant::now() + wait, id, timer));
            }
        }
    }

    fn insert(
        &mut self,
        id: u32,
        own: Option<String>,
        dictated: Dictated,
        instead: Option<NotTyped>,
    ) {
        let replaces = self.selected.take();
        let (text, send) = (dictated.text.clone(), dictated.send);
        // A changed text is no dictation, and the last one is known already.
        let is_new = replaces.is_none() && !self.repeats && !text.trim().is_empty();
        if is_new {
            *lock(&self.float.shared.last) = Some(text.clone());
            self.forget_at = Some(Instant::now() + REMEMBER);
        }
        let (app, name) = (self.app.clone(), self.app_in_front.name.clone());
        let keep = move |outcome| {
            // It may be a password.
            let secret = outcome == Outcome::Kept(NotTyped::PasswordField);
            if is_new && !secret {
                let engine = &app.state::<App>().engine;
                engine.keep_dictation(&dictated, name.as_deref());
                dictations_changed(&app);
            }
        };
        let inserted = move |outcome| Msg::Control(Input::Inserted { id, outcome });
        if instead == Some(NotTyped::Escaped) {
            // Esc means "do not paste", in our own windows too, and what is on
            // the clipboard stays: the card offers to copy.
            let outcome = Outcome::Kept(NotTyped::Escaped);
            self.float.send(inserted(outcome));
            std::thread::spawn(move || keep(outcome));
            return;
        }
        if let Some(own) = own {
            let sent = self.app.get_webview_window(&own).is_some()
                && self.app.emit_to(&own, "dictation-insert", &*text).is_ok();
            let outcome = if sent {
                Outcome::Typed
            } else {
                clipboard::write(&text);
                Outcome::Copied(NotTyped::MovedAway)
            };
            self.float.send(inserted(outcome));
            // On a disk, which nobody should wait for.
            std::thread::spawn(move || keep(outcome));
            return;
        }
        if let Some(why) = instead {
            let outcome = if clipboard::write(&text) {
                Outcome::Copied(why)
            } else {
                Outcome::Kept(why)
            };
            self.float.send(inserted(outcome));
            std::thread::spawn(move || keep(outcome));
            return;
        }
        let way = target::Way {
            target: self.target,
            was_allowed: self.settings.accessibility_was_allowed,
            before: self.before,
            replaces,
        };
        let learns = self.learns && is_new;
        let kind = apps::kind(self.app_in_front.id.as_deref());
        let number = self.float.end_watching();
        let (app, float) = (self.app.clone(), self.float.clone());
        std::thread::spawn(move || {
            if text.is_empty() {
                target::send(&app, way.target, None);
                return float.send(inserted(Outcome::Typed));
            }
            let (outcome, typed) = target::insert(&app, &way, &text);
            let sent = send
                && outcome == Outcome::Typed
                && target::send(&app, way.target, typed.as_ref().map(|t| &t.0));
            // What was sent cannot be taken back, or be gone on with.
            *lock(&float.shared.typed) = typed.as_ref().map(|t| t.0).filter(|_| !sent);
            float.send(inserted(outcome));
            keep(outcome);
            if let (Some((_, typed)), true, Some(target)) = (typed, learns && !sent, way.target) {
                // Only where our own text stands is read, so not a terminal in
                // one of the panes of an editor.
                if matches!(kind, apps::Kind::Ordinary | apps::Kind::Editor) {
                    voice::watch(&app, &float, target, &typed, number);
                } else {
                    float.send(Msg::Looked(CorrectionLook::NotHere));
                }
            }
        });
    }

    /// A dictation that was ended with Esc and overtaken by the next one: it
    /// is the last text for a moment and goes into the history, nothing more.
    fn remember(&mut self, id: u32, text: Zeroizing<String>, spoken: Zeroizing<String>) {
        let name = self.finished.iter().find(|(known, _)| *known == id);
        let name = name.and_then(|(_, name)| name.clone());
        *lock(&self.float.shared.last) = Some(text.clone());
        self.forget_at = Some(Instant::now() + REMEMBER);
        let app = self.app.clone();
        let send = false;
        // On a disk, which nobody should wait for.
        std::thread::spawn(move || {
            let dictated = Dictated { text, spoken, send };
            app.state::<App>()
                .engine
                .keep_dictation(&dictated, name.as_deref());
            dictations_changed(&app);
        });
    }

    fn paste(&mut self) {
        if self.control.text().is_empty() || !clipboard::write(self.control.text()) {
            return;
        }
        self.input(Input::Copied);
        let (app, float) = (self.app.clone(), self.float.clone());
        std::thread::spawn(move || {
            if target::paste(&app) {
                float.send(Msg::Control(Input::Settled));
            }
        });
    }

    /// Only while it listens, however that ends. Not during a meeting, whose
    /// other people would be silent too.
    fn hush(&mut self) {
        let listening = matches!(self.control.shown(), DictationStatus::Listening { .. });
        if !listening || !self.settings.hush || self.recording.is_some() {
            self.hush_at = None;
            return end_hush(&self.app);
        }
        if self.hush_at.is_some_and(|at| at <= Instant::now()) {
            self.hush_at = None;
            // Tests leave the sound of this Mac alone.
            if !cfg!(feature = "dev-harness") {
                let hush = md_audio::Hush::start();
                *lock(&self.float.shared.hush) = hush;
            }
        }
    }

    /// Not during a meeting: the microphone would hear it.
    fn play(&self, sound: Sound) {
        if self.settings.sounds && self.recording.is_none() {
            on_main(&self.app, move |_| sound::play(sound));
        }
    }

    fn open(&self, action: FloatAction) {
        let label = match action {
            FloatAction::Dictate
            | FloatAction::PasteLast
            | FloatAction::Rewrite
            | FloatAction::Improve => return,
            FloatAction::Notetaker => windows::NOTETAKER,
            FloatAction::QuickNotes => windows::QUICK_NOTES,
        };
        on_main(&self.app, move |app| windows::open(app, label));
    }

    fn dictation(&mut self, event: DictationEvent) {
        let to = match self.control.own() {
            Some((own, _)) => own.to_owned(),
            None => panel::LABEL.to_owned(),
        };
        match event {
            DictationEvent::Hearing => {
                self.input(Input::Hearing);
                self.play(Sound::Start);
                let own = if self.settings.sounds {
                    START_SOUND
                } else {
                    Duration::ZERO
                };
                self.hush_at = Some(Instant::now() + own);
            }
            DictationEvent::ModelReady => {
                if let Some(timing) = &mut self.timing {
                    timing.ready(Instant::now());
                }
                self.input(Input::ModelReady);
            }
            DictationEvent::AllHeard => {
                if let Some(timing) = &mut self.timing {
                    timing.heard(Instant::now());
                }
            }
            DictationEvent::Ended(error) => self.input(Input::Ended(error)),
            DictationEvent::Level(level) => {
                let _ = self.app.emit_to(to, "dictation-level", level);
            }
            DictationEvent::Words { settled, partial } => {
                if !self.control.is_busy() {
                    return;
                }
                if let Some(timing) = &mut self.timing {
                    timing.words(Instant::now());
                }
                let room = TAIL.saturating_sub(partial.chars().count());
                let words = DictationWords {
                    id: self.control.id(),
                    settled: tail(&settled, room).to_owned(),
                    partial: tail(&partial, TAIL).to_owned(),
                };
                let _ = self.app.emit_to(to, "dictation-words", words);
            }
        }
    }

    fn escape(&mut self) {
        if self.dragging {
            self.end_drag(None);
        } else {
            self.input(Input::Escape);
        }
    }

    fn follow(&mut self) {
        match on_main(&self.app, panel::follow).flatten() {
            Some((_, true)) => {}
            Some((place, false)) => self.end_drag(Some(place)),
            None => self.end_drag(None),
        }
    }

    fn end_drag(&mut self, place: Option<FloatPlace>) {
        self.dragging = false;
        if let Some(place) = place.filter(|place| *place != self.settings.place) {
            self.settings.place = place;
            if change(&self.app, |f| f.place = place).is_err() {
                log::warn!("the place of the control could not be kept");
            }
        }
        on_main(&self.app, |_| panel::end_drag());
        self.input(Input::DragEnd);
        self.draw();
    }

    fn moved(&mut self) {
        self.check_access();
        if self.dragging || self.control.is_busy() {
            return;
        }
        on_main(&self.app, |_| panel::choose_screen());
        self.draw();
    }

    fn reload(&mut self) {
        if let Ok(settings) = self.app.state::<App>().engine.store.settings() {
            self.learns = settings.learn_words;
            self.voice = settings.online.voice;
            if !self.learns {
                self.float.end_watching();
                self.offer = None;
                self.waiting.clear();
            }
            let before = std::mem::replace(&mut self.settings, settings.floating);
            if before.place != self.settings.place || before.show != self.settings.show {
                self.draw();
            }
        }
        self.allowed = access::allowed();
        self.watch_keys();
        self.remember_access();
        check::settings_changed(&self.app);
    }

    /// macOS does not say when a person allows it or takes it away.
    fn check_access(&mut self) {
        let allowed = access::allowed();
        if allowed != self.allowed {
            self.allowed = allowed;
            self.watch_keys();
            self.remember_access();
        }
    }

    fn remember_access(&mut self) {
        if self.allowed && !self.settings.accessibility_was_allowed {
            self.settings.accessibility_was_allowed =
                change(&self.app, |f| f.accessibility_was_allowed = true).is_ok();
        }
    }

    fn watch_keys(&mut self) {
        let (settings, allowed) = (self.settings.clone(), self.allowed);
        let (float, paused) = (self.float.clone(), self.paused);
        let shortcuts = on_main(&self.app, move |app| {
            if paused {
                keys::choose(app);
                None
            } else {
                Some(keys::watch(&settings, allowed, &float))
            }
        });
        if let Some(shortcuts) = shortcuts.flatten() {
            if shortcuts != self.shortcuts {
                self.shortcuts = shortcuts;
                let _ = self.app.emit("shortcuts-changed", ());
            }
        }
    }

    /// An offer that has become quiet stays for as long as the pointer is on
    /// it.
    fn offer(&mut self) {
        let held = self.offers && self.control.form() == FloatForm::Open;
        self.offers = self
            .call
            .as_ref()
            .is_some_and(|call| call.question == CallQuestion::Record && (!call.quiet || held));
    }

    /// A question about a call takes the place of the resting control and its
    /// buttons. Dictation goes first.
    fn form(&self) -> FloatForm {
        match self.control.form() {
            FloatForm::Live if self.is_circle() => FloatForm::Busy,
            // It was not listening, so there is nothing to show yet.
            FloatForm::Live if self.repeats => FloatForm::Rest,
            FloatForm::Rest | FloatForm::Open if self.offer.is_some() => FloatForm::Learn,
            FloatForm::Rest | FloatForm::Open if self.offers => FloatForm::Call,
            FloatForm::Rest | FloatForm::Open if self.asks_to_stop() => FloatForm::Card,
            form => form,
        }
    }

    /// It listens no more, and the text takes longer than a moment.
    fn is_circle(&self) -> bool {
        let finishing = matches!(self.control.shown(), DictationStatus::Finishing { .. });
        finishing && self.circle_at.is_none()
    }

    fn asks_to_stop(&self) -> bool {
        let call = self.call.as_ref();
        call.is_some_and(|call| call.question == CallQuestion::Stop)
    }

    fn is_visible(&self) -> bool {
        self.settings.show
            || self.dragging
            || self.offers
            || self.offer.is_some()
            || self.asks_to_stop()
            || self.control.shown() != DictationStatus::Idle
    }

    /// Gives the window the size of what is shown.
    fn draw(&mut self) {
        self.shrink = None;
        if self.dragging {
            return;
        }
        if !self.is_visible() {
            self.drawn = None;
            on_main(&self.app, panel::hide);
            return;
        }
        let (form, place, height) = (self.form(), self.settings.place, self.height);
        self.drawn = Some(form);
        let float = self.float.clone();
        on_main(&self.app, move |app| {
            if app.get_webview_window(panel::LABEL).is_none() {
                if let Err(e) = panel::create(app, &float) {
                    return log::warn!("the floating control could not be shown: {e}");
                }
            }
            panel::draw(app, form, place, height);
        });
    }

    /// Tells the pages what has changed. A growing window grows first; a
    /// shrinking one waits for the page.
    fn publish(&mut self) {
        // Esc also closes the card it left behind.
        let busy = self.control.is_busy() || self.dragging || self.control.shows_escaped();
        if busy != self.escape {
            self.escape = busy;
            on_main(&self.app, move |_| keys::watch_escape(busy));
        }
        self.tell_own();
        let status = FloatStatus {
            form: self.form(),
            place: self.settings.place,
            dictation: self.control.shown(),
            rewrites: self.control.rewrites(),
            voice: self.voice,
            learn: self.offer.as_ref().map(|o| o.shown(self.waiting.len())),
            recording: self.recording,
            call: self.call.clone(),
            shortcuts: self.shortcuts.clone(),
        };
        let visible = self.is_visible();
        match self.drawn {
            None if visible => self.draw(),
            Some(_) if !visible && self.shrink.is_none() => {
                self.shrink = Some(Instant::now() + SHRUNK);
            }
            Some(drawn) if drawn != status.form && !self.dragging => {
                if room(status.form) >= room(drawn) {
                    self.draw();
                } else if self.shrink.is_none() {
                    self.shrink = Some(Instant::now() + SHRUNK);
                }
            }
            _ => {}
        }
        let mut last = lock(&self.float.shared.status);
        if *last != status {
            *last = status.clone();
            drop(last);
            let _ = self.app.emit_to(panel::LABEL, "float-status", status);
        }
    }

    fn tell_own(&mut self) {
        let now = self.control.own().map(|(w, s)| (w.to_owned(), s.clone()));
        if now == self.told {
            return;
        }
        if let Some((window, _)) = &self.told {
            if now.as_ref().is_none_or(|(w, _)| w != window) {
                let idle = DictationStatus::Idle;
                let _ = self.app.emit_to(window, "dictation-status", idle);
            }
        }
        if let Some((window, status)) = &now {
            let _ = self.app.emit_to(window, "dictation-status", status);
        }
        self.told = now;
    }
}

fn room(form: FloatForm) -> u8 {
    match form {
        FloatForm::Dragged | FloatForm::Rest | FloatForm::Busy => 0,
        FloatForm::Open => 1,
        FloatForm::Call | FloatForm::Learn => 2,
        FloatForm::Live | FloatForm::Card => 3,
    }
}

/// The last characters of a text.
fn tail(text: &str, most: usize) -> &str {
    match most.checked_sub(1) {
        None => "",
        Some(skip) => text
            .char_indices()
            .rev()
            .nth(skip)
            .map_or(text, |(at, _)| &text[at..]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_gets_the_end_of_a_long_text() {
        assert_eq!(tail("வணக்கம்", 100), "வணக்கம்");
        assert_eq!(tail("abc", 2), "bc");
        assert_eq!(tail("ab👋c", 2), "👋c");
        assert_eq!(tail("abc", 0), "");
    }
}
