//! When to offer to record a call, and when to ask whether to stop. No macOS
//! calls and no clock of its own, so every case can be tested. See
//! docs/calls.md.

mod apps;
#[cfg(test)]
mod tests;

use apps::{call_app, CallApp};
use md_types::{CallNotice, CallQuestion, CallReminders};
use std::time::{Duration, Instant};

/// Shorter is a sound check or a voice message.
const CALL: Duration = Duration::from_secs(4);
/// People also search in a browser and send voice messages.
const UNSURE_CALL: Duration = Duration::from_secs(10);
/// Longer without the microphone and it was not one call.
const BREAK: Duration = Duration::from_secs(5);
/// A call that is known may lose the microphone while someone changes it or
/// reconnects.
const GONE: Duration = Duration::from_secs(15);
/// How long an offer is shown before it becomes quiet.
const OFFER: Duration = Duration::from_secs(7);
/// A call that begins later is not what is being recorded.
const JOINED: Duration = Duration::from_secs(5 * 60);
/// Time to say that the recording should go on.
const LAST_CHANCE: Duration = Duration::from_secs(20);

struct Call {
    app: &'static CallApp,
    since: Instant,
    last: Instant,
    /// It has lasted long enough.
    certain: bool,
    /// There is nothing more to offer.
    settled: bool,
    recorded: bool,
}

impl Call {
    fn new(app: &'static CallApp, now: Instant) -> Self {
        Self {
            app,
            since: now,
            last: now,
            certain: false,
            settled: false,
            recorded: false,
        }
    }

    fn lasts(&self) -> Duration {
        if self.app.also_listens {
            UNSURE_CALL
        } else {
            CALL
        }
    }
}

struct Recording {
    id: String,
    since: Instant,
    /// A call that begins later still belongs to it, such as after a lost
    /// connection.
    had_call: bool,
    /// The call that ended, until a person has answered.
    ended: Option<&'static CallApp>,
}

struct Open {
    notice: CallNotice,
    app: &'static CallApp,
    since: Instant,
}

/// What a person wants to happen.
#[derive(Debug, PartialEq, Eq)]
pub enum CallAnswer {
    Record,
    /// Stop the recording of this meeting.
    Stop(String),
}

#[derive(Default)]
pub struct CallWatch {
    /// At most one for each app of our list, so it stays short.
    calls: Vec<Call>,
    recording: Option<Recording>,
    open: Option<Open>,
    ids: u32,
}

impl CallWatch {
    pub fn notice(&self) -> Option<&CallNotice> {
        self.open.as_ref().map(|open| &open.notice)
    }

    /// The bundle identifiers of the app the notice is about.
    pub fn notice_bundles(&self) -> &'static [&'static str] {
        self.open.as_ref().map_or(&[], |open| open.app.bundles)
    }

    /// `inputs` are the bundles of the processes that use a microphone now,
    /// without this app, or None if macOS did not say. Returns the meeting to
    /// stop without an answer, if a person has allowed that.
    pub fn look(
        &mut self,
        inputs: Option<&[String]>,
        recording: Option<&str>,
        wishes: &CallReminders,
        now: Instant,
    ) -> Option<String> {
        self.follow_recording(recording, now);
        if let Some(inputs) = inputs {
            self.follow_calls(inputs, now);
        }
        self.join();
        if !wishes.ask_to_stop {
            self.forget_ended();
        }
        if self.is_out_of_time(wishes, now) {
            self.open = None;
            return self.forget_ended();
        }
        let wanted = self.wanted(wishes);
        self.show(wanted, wishes, now);
        None
    }

    /// Does nothing for a notice that has gone meanwhile.
    pub fn answer(&mut self, id: u32, yes: bool) -> Option<CallAnswer> {
        let open = self.open.take_if(|open| open.notice.id == id)?;
        match open.notice.question {
            CallQuestion::Record => {
                self.settle_offers();
                yes.then_some(CallAnswer::Record)
            }
            CallQuestion::Stop => {
                let meeting = self.forget_ended()?;
                yes.then_some(CallAnswer::Stop(meeting))
            }
        }
    }

    fn follow_recording(&mut self, id: Option<&str>, now: Instant) {
        if self.recording.as_ref().map(|r| r.id.as_str()) == id {
            return;
        }
        self.recording = id.map(|id| Recording {
            id: id.to_owned(),
            since: now,
            had_call: false,
            ended: None,
        });
        for call in &mut self.calls {
            call.recorded = false;
        }
    }

    fn follow_calls(&mut self, inputs: &[String], now: Instant) {
        for app in inputs.iter().filter_map(|bundle| call_app(bundle)) {
            match self.calls.iter_mut().find(|c| c.app.name == app.name) {
                Some(call) => call.last = now,
                None => self.calls.push(Call::new(app, now)),
            }
        }
        for call in &mut self.calls {
            call.certain |= call.last == now && now - call.since >= call.lasts();
        }
        let mut ended = None;
        self.calls.retain(|call| {
            let most = if call.certain { GONE } else { BREAK };
            let stays = now - call.last < most;
            if !stays && call.recorded {
                ended = Some(call.app);
            }
            stays
        });
        if let (Some(recording), Some(app)) = (&mut self.recording, ended) {
            recording.ended = Some(app);
        }
    }

    /// Which calls the recording is about.
    fn join(&mut self) {
        let Some(recording) = &mut self.recording else {
            return;
        };
        for call in &mut self.calls {
            // Whoever stops recording during a call does not want it offered.
            call.settled = true;
            if call.certain && (recording.had_call || call.since <= recording.since + JOINED) {
                call.recorded = true;
            }
        }
        recording.had_call |= self.calls.iter().any(|call| call.recorded);
    }

    fn is_out_of_time(&self, wishes: &CallReminders, now: Instant) -> bool {
        wishes.stop_unasked
            && self.open.as_ref().is_some_and(|open| {
                open.notice.stops_soon && self.calls.is_empty() && now - open.since >= LAST_CHANCE
            })
    }

    fn wanted(&self, wishes: &CallReminders) -> Option<(CallQuestion, &'static CallApp)> {
        if let Some(recording) = &self.recording {
            // Someone may be joining again, or going on in another app.
            let app = recording.ended.filter(|_| self.calls.is_empty())?;
            return Some((CallQuestion::Stop, app));
        }
        let call = self.calls.iter().find(|c| c.certain && !c.settled)?;
        wishes.offer.then_some((CallQuestion::Record, call.app))
    }

    fn show(
        &mut self,
        wanted: Option<(CallQuestion, &'static CallApp)>,
        wishes: &CallReminders,
        now: Instant,
    ) {
        let Some((question, app)) = wanted else {
            self.open = None;
            return;
        };
        let stops_soon = question == CallQuestion::Stop && wishes.stop_unasked;
        let same = self.open.as_mut().filter(|open| {
            let n = &open.notice;
            n.question == question && n.app == app.name && n.stops_soon == stops_soon
        });
        if let Some(open) = same {
            open.notice.quiet = question == CallQuestion::Record && now - open.since >= OFFER;
            return;
        }
        self.ids += 1;
        self.open = Some(Open {
            notice: CallNotice {
                id: self.ids,
                question,
                app: app.name.to_owned(),
                icon: None,
                quiet: false,
                stops_soon,
            },
            app,
            since: now,
        });
    }

    /// One answer is for every call of now: nobody holds two.
    fn settle_offers(&mut self) {
        for call in &mut self.calls {
            call.settled = true;
        }
    }

    /// Returns the meeting whose call it was.
    fn forget_ended(&mut self) -> Option<String> {
        let recording = self.recording.as_mut()?;
        recording.ended.take().map(|_| recording.id.clone())
    }
}
