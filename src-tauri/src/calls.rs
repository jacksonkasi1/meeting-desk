//! Watches for calls in other apps and carries out what a person answers. What
//! to ask, and when, is decided in md_engine::calls. See docs/calls.md.

use crate::app_icon;
use crate::float::{on_main, Msg as FloatMsg};
use crate::state::App;
use md_engine::calls::{CallAnswer, CallWatch};
use md_types::*;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

/// macOS is asked this often, and never while both switches are off.
const LOOK: Duration = Duration::from_secs(2);

enum Msg {
    Settings,
    Answer { id: u32, yes: bool },
}

pub struct Calls {
    to: Sender<Msg>,
    notice: Arc<Mutex<Option<CallNotice>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Calls {
    /// Once the app's state is there.
    pub fn start(app: &AppHandle) -> Self {
        let (to, from) = channel();
        let notice = Arc::new(Mutex::new(None));
        // A test must not depend on the calls of whoever runs it.
        if !cfg!(feature = "dev-harness") {
            let desk = Desk {
                app: app.clone(),
                watch: CallWatch::default(),
                wishes: CallReminders::default(),
                notice: notice.clone(),
                icon: None,
                floats: None,
            };
            let started = std::thread::Builder::new()
                .name("calls".into())
                .spawn(move || desk.run(&from));
            if started.is_err() {
                log::warn!("calls could not be watched");
            }
        }
        Self { to, notice }
    }

    pub fn notice(&self) -> Option<CallNotice> {
        lock(&self.notice).clone()
    }

    pub fn answer(&self, id: u32, yes: bool) {
        let _ = self.to.send(Msg::Answer { id, yes });
    }

    pub fn settings_changed(&self) {
        let _ = self.to.send(Msg::Settings);
    }
}

struct Desk {
    app: AppHandle,
    watch: CallWatch,
    wishes: CallReminders,
    notice: Arc<Mutex<Option<CallNotice>>>,
    /// The icon for the notice with this number.
    icon: Option<(u32, Option<String>)>,
    /// What the floating control was told last.
    floats: Option<CallNotice>,
}

impl Desk {
    fn run(mut self, from: &Receiver<Msg>) {
        self.reload();
        loop {
            let msg = if self.wishes.offer || self.wishes.ask_to_stop {
                from.recv_timeout(LOOK)
            } else {
                from.recv().map_err(|_| RecvTimeoutError::Disconnected)
            };
            match msg {
                Ok(Msg::Settings) => self.reload(),
                Ok(Msg::Answer { id, yes }) => {
                    let answer = self.watch.answer(id, yes);
                    self.obey(answer);
                }
                Err(RecvTimeoutError::Timeout) => self.look(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
            self.publish();
        }
    }

    fn reload(&mut self) {
        if let Ok(settings) = self.app.state::<App>().engine.store.settings() {
            self.wishes = settings.call_reminders;
        }
        if !self.wishes.offer && !self.wishes.ask_to_stop {
            self.watch = CallWatch::default();
        }
    }

    fn look(&mut self) {
        let inputs = md_audio::microphone_users().ok();
        let recording = self.recording();
        let stop = self.watch.look(
            inputs.as_deref(),
            recording.as_deref(),
            &self.wishes,
            Instant::now(),
        );
        self.obey(stop.map(CallAnswer::Stop));
    }

    fn recording(&self) -> Option<String> {
        self.app
            .state::<App>()
            .engine
            .recording_status()
            .filter(|status| status.phase != RecordingPhase::Stopping)
            .map(|status| status.meeting_id)
    }

    fn obey(&self, answer: Option<CallAnswer>) {
        match answer {
            None => {}
            // The Notetaker asks for permission and says what is wrong.
            Some(CallAnswer::Record) => self
                .app
                .state::<App>()
                .float
                .send(FloatMsg::Press(FloatAction::Notetaker)),
            Some(CallAnswer::Stop(meeting)) => {
                // Another recording may have begun since.
                if self.recording().as_ref() != Some(&meeting) {
                    return;
                }
                let app = self.app.clone();
                std::thread::spawn(move || {
                    if let Err(e) = app.state::<App>().engine.stop_recording() {
                        let _ = app.emit("notice", e);
                    }
                });
            }
        }
    }

    fn publish(&mut self) {
        let notice = self.watch.notice().cloned().map(|notice| CallNotice {
            icon: self.icon_for(notice.id),
            ..notice
        });
        let changed = {
            let mut last = lock(&self.notice);
            let changed = *last != notice;
            last.clone_from(&notice);
            changed
        };
        if changed {
            let _ = self.app.emit_to("main", "call-notice", &notice);
        }
        // The main window shows it too; once is enough for whoever is there.
        let floats = notice.filter(|_| !self.is_main_in_front());
        if floats != self.floats {
            self.floats.clone_from(&floats);
            self.app.state::<App>().float.send(FloatMsg::Call(floats));
        }
    }

    /// Read once for each notice.
    fn icon_for(&mut self, id: u32) -> Option<String> {
        if self.icon.as_ref().is_none_or(|(known, _)| *known != id) {
            let bundles = self.watch.notice_bundles();
            let icon = on_main(&self.app, move |_| app_icon::of(bundles)).flatten();
            self.icon = Some((id, icon));
        }
        self.icon.as_ref().and_then(|(_, icon)| icon.clone())
    }

    fn is_main_in_front(&self) -> bool {
        self.app
            .get_webview_window("main")
            .is_some_and(|window| window.is_focused().unwrap_or(false))
    }
}
