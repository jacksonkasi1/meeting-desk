//! Dictation: what one person says into one microphone, as text for wherever
//! the cursor is. Sound and words are held in memory only. It listens with the
//! code and the models of the live words, beside a recording or without one.

pub(crate) mod form;
mod models;
mod run;
mod sound;
#[cfg(test)]
mod tests;
mod text;
mod words;

pub(crate) use text::prepared;
pub use text::{again_in, Dictated};
pub use words::DictationEvent;

use crate::dictionary::Dictionary;
use crate::live::language::Languages;
use crate::live::listener::{Listener, FLOW};
use crate::live::speakers::Speakers;
use crate::live::tee::Heard;
use crate::live::{Choice, Room};
use crate::queue::{LiveRoom, Queue};
use crate::reader::ms_to_samples;
use crate::speakers::Side;
use crate::voice;
use crate::{Events, Providers};
use md_store::Store;
use md_types::*;
use models::{Kept, Loaded};
use run::Run;
use sound::{Ear, Open};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const LISTEN_EVERY: Duration = Duration::from_millis(100);
/// It ends by itself after this long without speech, or in all.
const SILENCE_MS: i64 = 60_000;
const LONGEST_MS: i64 = 600_000;
/// A microphone that works always delivers something, silence too.
const NOTHING_ARRIVES: Duration = Duration::from_secs(8);
/// People let go of the key before they have finished the last word.
const TAIL: Duration = Duration::from_millis(200);
const LONGEST_FINISH: Duration = Duration::from_secs(30);
/// To connect to a service takes over a second, which nobody should wait for
/// each time.
const SERVICE_STAYS: u32 = 300;
/// Silence that ends the last line as a pause would.
const CLOSING_MS: i64 = 700;

/// At most one dictation, and the models left loaded by the last.
#[derive(Clone)]
pub(crate) struct Dictations(Arc<Inner>);

struct Inner {
    store: Store,
    providers: Arc<dyn Providers>,
    events: Events,
    queue: Queue,
    open: Open,
    now: Mutex<Option<Arc<Run>>>,
    kept: Kept,
    /// Stops the models themselves. Only for the end of the app: stopping one
    /// in mid-work can end its process, which a meeting may be using, and
    /// loading it again for the next dictation takes longer than waiting.
    quit: CancelToken,
}

impl Dictations {
    pub fn new(store: Store, providers: Arc<dyn Providers>, events: Events, queue: Queue) -> Self {
        Self::with_microphone(store, providers, events, queue, Arc::new(sound::open))
    }

    fn with_microphone(
        store: Store,
        providers: Arc<dyn Providers>,
        events: Events,
        queue: Queue,
        open: Open,
    ) -> Self {
        Self(Arc::new(Inner {
            store,
            providers,
            events,
            kept: Kept::new(queue.clone()),
            queue,
            open,
            now: Mutex::default(),
            quit: CancelToken::default(),
        }))
    }

    #[cfg(test)]
    pub fn start(&self, show_words: bool) -> Result<()> {
        self.start_for(show_words, false)
    }

    /// `changes_text` if what is said is what to do with a selected text,
    /// which a text model of this Mac then does.
    pub fn start_for(&self, show_words: bool, changes_text: bool) -> Result<()> {
        let inner = &self.0;
        let mut now = inner.now();
        if now.as_ref().is_some_and(|run| !run.has_ended()) {
            return Err(AppError::new(
                ErrorCode::InvalidState,
                "A dictation is already in progress.",
            ));
        }
        let settings = inner.store.settings()?;
        let model = models::choose(&*inner.providers, &inner.queue, &settings)?;
        let models = Loaded::new(&*inner.providers, model.clone())?;
        let light = !changes_text && needs_no_model(&settings, &model);
        let room = inner.queue.reserve_for_dictation(model, light);
        let run = Arc::new(Run::new(inner.events.clone(), show_words));
        let session = Session {
            inner: inner.clone(),
            run: run.clone(),
            settings,
            room,
        };
        std::thread::Builder::new()
            .name("dictation".into())
            .spawn(move || session.run(models))
            .map_err(|_| AppError::internal("Dictation could not start."))?;
        *now = Some(run);
        Ok(())
    }

    pub fn finish(&self) -> Result<Zeroizing<String>> {
        let deadline = Instant::now() + LONGEST_FINISH;
        let run = self.0.now().clone().ok_or_else(not_dictating)?;
        if run.ask_to_finish() {
            run.wait(Instant::now() + TAIL);
            run.close_microphone();
        }
        let ended = run.wait(deadline);
        let text = run.collect(ended.unwrap_or_else(|| Err(too_slow())));
        self.0.now().take_if(|now| Arc::ptr_eq(now, &run));
        text
    }

    pub fn cancel(&self) {
        let run = self.0.now().take();
        if let Some(run) = run {
            run.cancel();
        }
    }

    pub fn is_running(&self) -> bool {
        self.0.now().as_ref().is_some_and(|run| !run.has_ended())
    }

    pub fn shutdown(&self) {
        self.0.quit.cancel();
        self.cancel();
    }
}

impl Inner {
    fn now(&self) -> MutexGuard<'_, Option<Arc<Run>>> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Whether a dictation is heard by a service and written as it was said. Then
/// nothing of this Mac's memory is needed for it, and the meetings that are
/// being written need not stop: a person who dictates often would otherwise
/// keep them waiting for hours. A style for one app counts for all, as the
/// app is only known at the end.
fn needs_no_model(settings: &Settings, model: &Choice) -> bool {
    let writing = &settings.writing;
    let in_app = |own: &AppStyle| writing.clone().for_app(Some(&own.app)).is_on();
    let tidies = writing.is_on() || writing.app_styles.iter().any(in_app);
    voice::is_online(&model.0) && !tidies
}

fn not_dictating() -> AppError {
    AppError::new(
        ErrorCode::InvalidState,
        "There is no dictation in progress.",
    )
}

fn too_slow() -> AppError {
    AppError::new(
        ErrorCode::InvalidState,
        "The last words could not be written in time.",
    )
    .with_action("Try again. If it keeps happening, choose a smaller speech model in AI Models.")
}

/// What the thread of one dictation works with.
struct Session {
    inner: Arc<Inner>,
    run: Arc<Run>,
    settings: Settings,
    room: LiveRoom,
}

impl Session {
    fn run(self, models: Loaded) {
        let Self {
            inner,
            run,
            settings,
            room,
        } = self;
        let mut models = inner.kept.take(&models.model).unwrap_or(models);
        models.forget_words();
        let listen = || {
            let listening = Listening {
                inner: &inner,
                run: &run,
                settings: &settings,
                room: &room,
            };
            listening.run(&mut models)
        };
        let result = catch_unwind(AssertUnwindSafe(listen)).unwrap_or_else(|_| {
            Err(AppError::internal(
                "Dictation stopped because of an internal fault.",
            ))
        });
        run.close_microphone();
        if run.is_cancelled() {
            // What a service has not been sent yet is not sent any more.
            models.forget_words();
        }
        if let (Err(e) | Ok(Some(e)), false) = (&result, run.is_cancelled()) {
            log::warn!("dictation ended early: {:?}", e.code);
        }
        // Before the room is given back, so that nothing else is loaded in
        // between, and before anybody can start the next one.
        // A model that failed is loaded from scratch next time.
        let works = result.is_ok() || run.is_cancelled() && !inner.quit.is_cancelled();
        let model = models.model.0.clone();
        let kept = (works && models.ready).then(|| inner.kept.put(models));
        drop(room);
        run.end(result.and_then(|fault| fault.map_or(Ok(()), Err)));
        drop(run);
        if let Some(number) = kept {
            let seconds = || inner.store.settings().map_or(0, |s| stays(&s, &model));
            inner.kept.watch(number, seconds);
        }
    }
}

/// For how many seconds a model waits for the next dictation. A service only
/// while it is chosen: switched off, its connection ends at once.
fn stays(settings: &Settings, model: &str) -> u32 {
    if !voice::is_online(model) {
        return settings.idle_unload_seconds;
    }
    let now = voice::chosen(settings, voice::Speech::Live);
    match now {
        Ok(Some((id, _))) if id == model => SERVICE_STAYS,
        _ => 0,
    }
}

struct Listening<'a> {
    inner: &'a Inner,
    run: &'a Run,
    settings: &'a Settings,
    room: &'a LiveRoom,
}

impl Listening<'_> {
    /// Returns why words may be missing although the models work.
    fn run(&self, models: &mut Loaded) -> Result<Option<AppError>> {
        let quit = &self.inner.quit;
        let (ear, heard, overflow) = Ear::new(self.run.words.clone());
        let language = self.settings.default_language.clone();
        let mut listener = Listener::new(Speakers::none());
        listener.language = Languages::new(language, self.settings.candidate_languages.clone());
        listener.language.hints = Dictionary::new(&self.settings.dictionary).hints();
        listener.drafts = self.run.words.are_shown();

        let open = || {
            let microphone = (self.inner.open)(&self.settings.sources, Box::new(ear))?;
            Ok::<_, AppError>(self.run.opened(microphone))
        };
        let options = listener.language.options();
        // A call takes over a second to connect and needs nothing of this Mac,
        // so it does not wait for the microphone, nor the other way round.
        let opened = if voice::is_online(&models.model.0) && !models.is_ready() {
            std::thread::scope(|scope| {
                let microphone = scope.spawn(open);
                self.room.clear(&models.model, quit);
                let ready = models.warm_up(self.room, &options, quit);
                let fault = || AppError::internal("The microphone could not be opened.");
                let opened = microphone.join().map_err(|_| fault())??;
                ready.map(|()| opened)
            })?
        } else {
            open()?
        };
        if !opened {
            // Given up, or finished, while it was opening.
            return self.run.check().map(|()| None);
        }
        self.room.clear(&models.model, quit);
        self.run.check()?;
        models.warm_up(self.room, &options, quit)?;
        self.run.words.send(DictationEvent::ModelReady);

        let mut began = None;
        let mut fault = None;
        // Loading may have taken longer than a microphone may be silent.
        listener.last_heard = Instant::now();
        // What was said while it loaded is passed on at once.
        let mut round = Duration::ZERO;
        loop {
            self.run.check()?;
            let mut present = models.present(self.room);
            let over = self.hear(&heard, &mut listener, &mut present, &mut began, round)?;
            round = LISTEN_EVERY;
            if over {
                break;
            }
            if overflow.has_happened() {
                fault = Some(too_slow());
            } else if listener.last_heard.elapsed() > NOTHING_ARRIVES {
                fault = Some(microphone_gone());
            }
            listener.step(&mut present, &*self.run.words, quit)?;
            self.give_way();
            let said_ms = began.map_or(0, |(from, to)| to - from);
            let enough = listener.silence_ms() >= SILENCE_MS || said_ms >= LONGEST_MS;
            if fault.is_some() || enough {
                // What it has heard still arrives, and then the end.
                self.run.close_microphone();
            }
        }
        self.read_rest(&mut listener, models, began)?;
        Ok(fault)
    }

    /// Collects what arrives within one `round`. True once the microphone is
    /// closed and everything has arrived. `began` is where the sound began and
    /// where it ends so far, in ms.
    fn hear(
        &self,
        heard: &Receiver<Heard>,
        listener: &mut Listener,
        models: &mut crate::live::listener::Models,
        began: &mut Option<(i64, i64)>,
        round: Duration,
    ) -> Result<bool> {
        let deadline = Instant::now() + round;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            listener.flow(models, &*self.run.words, &self.inner.quit)?;
            let h = match heard.recv_timeout(left.min(FLOW)) {
                Ok(h) => h,
                Err(RecvTimeoutError::Timeout) if left > FLOW => continue,
                Err(RecvTimeoutError::Timeout) => return Ok(false),
                Err(RecvTimeoutError::Disconnected) => return Ok(true),
            };
            listener.follow(&h, models, &*self.run.words, &self.inner.quit)?;
            let from = h.start_us / 1000;
            let to = from + crate::reader::samples_to_ms(h.samples.len());
            *began = Some((began.map_or(from, |b| b.0), to));
        }
    }

    /// Reads everything that is still open.
    fn read_rest(
        &self,
        listener: &mut Listener,
        models: &mut Loaded,
        began: Option<(i64, i64)>,
    ) -> Result<()> {
        let Some((_, end)) = began else {
            return self.run.check();
        };
        listener.hear(&Heard {
            group: 0,
            sides: Arc::new([Side::Room]),
            track: 0,
            start_us: end * 1000,
            samples: Zeroizing::new(vec![0; ms_to_samples(CLOSING_MS)]),
        });
        listener.settle = true;
        loop {
            self.run.check()?;
            let before = listener.mix.ready_ms();
            let mut present = models.present(self.room);
            listener.step(&mut present, &*self.run.words, &self.inner.quit)?;
            if listener.mix.ready_ms() >= before {
                listener.last_words(&mut present, &*self.run.words, &self.inner.quit)?;
                return self.run.check();
            }
            self.give_way();
        }
    }

    /// Leaves a moment to the live words of a meeting, which wait for the same
    /// model.
    fn give_way(&self) {
        if !self.room.alone() {
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}

fn microphone_gone() -> AppError {
    AppError::new(
        ErrorCode::DeviceUnavailable,
        "The microphone is not delivering audio.",
    )
    .with_action("Reconnect it or choose another microphone.")
}
