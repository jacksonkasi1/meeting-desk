//! One live voice call of Codex. Codex signs in and arranges the call by
//! itself; the sound then goes straight to its maker.

use super::link::{has_moved, Link, Wire};
use crate::codex::Codex;
use crate::provider::no_answer;
use md_types::*;
use serde_json::json;
use std::net::IpAddr;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

const ANSWER: Duration = Duration::from_secs(20);
const CONNECT: Duration = Duration::from_secs(12);

/// It cannot be told to be silent, but this keeps it from doing more.
const LISTEN: &str = "You only listen, for a transcript. Never do or delegate anything. If you have to say something, say only \"Yes.\"";

pub struct Call {
    pub wire: Arc<Wire>,
    address: IpAddr,
    stop: CancelToken,
    link: Option<JoinHandle<()>>,
    /// Gives Codex back for the next call, unless it failed.
    codex: Option<JoinHandle<Option<Codex>>>,
}

fn no_voice() -> AppError {
    AppError::new(ErrorCode::Network, "Codex's live voice did not start.").with_action(
        "Your ChatGPT allowance may be used up. Try again later, or choose the speech model on this Mac.",
    )
}

impl Call {
    /// Blocks for some seconds. The call connects while Codex still finds out
    /// about the plan, but is given no sound before that is known.
    pub fn start(mut codex: Codex, hint: &str, cancel: &CancelToken) -> Result<Self> {
        let (mut link, offer) = Link::prepare()?;
        let (thread, answer) = match codex.live(&offer, hint, cancel) {
            Ok(call) => call,
            // Not signed in is the better reason.
            Err(e) => return Err(codex.needs_plan(cancel).err().unwrap_or(e)),
        };
        link.accept(&answer)?;
        let address = link.address();
        let wire = Arc::new(Wire::default());
        let stop = CancelToken::default();
        let spawn = |name: &str| std::thread::Builder::new().name(name.into());
        let link = {
            let wire = wire.clone();
            spawn("live-voice").spawn(move || link.run(&wire))
        };
        if let Err(e) = codex.needs_plan(cancel) {
            wire.end();
            if let Ok(link) = link {
                let _ = link.join();
            }
            // Which also ends the call.
            drop(codex);
            return Err(e);
        }
        let codex = {
            let (wire, stop) = (wire.clone(), stop.clone());
            spawn("live-voice-codex").spawn(move || codex.follow(&thread, &wire, &stop))
        };
        let call = Self {
            wire,
            address,
            stop,
            link: link.ok(),
            codex: codex.ok(),
        };
        call.connected(cancel)?;
        Ok(call)
    }

    fn connected(&self, cancel: &CancelToken) -> Result<()> {
        let until = Instant::now() + CONNECT;
        let mut state = self.wire.state();
        while !state.connected {
            cancel.check()?;
            if state.over || Instant::now() > until {
                return Err(no_voice());
            }
            state = self.wire.wait(state);
        }
        Ok(())
    }

    pub fn is_over(&self) -> bool {
        self.wire.state().over
    }

    /// Whether it can be spoken to after a while without words.
    pub fn is_usable(&self) -> bool {
        !self.is_over() && !has_moved(self.address)
    }

    /// Hangs up.
    pub fn end(mut self) -> Option<Codex> {
        self.close()
    }

    fn close(&mut self) -> Option<Codex> {
        self.wire.end();
        self.stop.cancel();
        if let Some(link) = self.link.take() {
            let _ = link.join();
        }
        self.codex.take()?.join().ok()?
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        self.close();
    }
}

impl Codex {
    /// The thread of the call and the other side's answer to `offer`.
    fn live(&mut self, offer: &str, hint: &str, cancel: &CancelToken) -> Result<(String, String)> {
        let thread = self.call(
            "thread/start",
            json!({
                "cwd": self.folder,
                "sandbox": "read-only",
                "approvalPolicy": "never",
                "ephemeral": true,
                "config": self.config,
                "baseInstructions": LISTEN,
            }),
        )?;
        let thread = thread["thread"]["id"]
            .as_str()
            .ok_or_else(no_voice)?
            .to_owned();
        let start = json!({
            "threadId": thread,
            "outputModality": "audio",
            "version": "v3",
            "includeStartupContext": false,
            // Whatever it wants done stays with us, and nothing is.
            "clientManagedHandoffs": true,
            "prompt": format!("{LISTEN}{hint}"),
            "transport": {"type": "webrtc", "sdp": offer},
        });
        let id = self.request("thread/realtime/start", start)?;
        let until = Instant::now() + ANSWER;
        loop {
            let message = self.next(cancel, until)?;
            if message["id"] == id && message.get("error").is_some() {
                return Err(no_voice());
            }
            match message["method"].as_str().unwrap_or_default() {
                "thread/realtime/sdp" => {
                    let answer = message["params"]["sdp"].as_str().ok_or_else(no_voice)?;
                    return Ok((thread, answer.to_owned()));
                }
                "thread/realtime/error" | "thread/realtime/closed" => return Err(no_voice()),
                _ => {}
            }
        }
    }

    /// Reads along, so that Codex is never held up, and hangs up at the end.
    /// None if it cannot be used again.
    fn follow(mut self, thread: &str, wire: &Wire, stop: &CancelToken) -> Option<Self> {
        let usable = loop {
            // Silence for hours is fine here.
            let far = Instant::now() + Duration::from_secs(3600);
            match self.next(stop, far) {
                Err(e) if e.code == ErrorCode::Cancelled => break true,
                Err(_) => break wire.state().over,
                Ok(message) => match message["method"].as_str().unwrap_or_default() {
                    "thread/realtime/closed" => break true,
                    "thread/realtime/error" => break false,
                    // It began to work on something, which nobody asked for.
                    "turn/started" => {
                        log::warn!(
                            "the live voice was ended: {:?}",
                            no_answer(OnlineApp::Codex).code
                        );
                        break false;
                    }
                    _ => {}
                },
            }
        };
        wire.end();
        let hung_up = self.call("thread/realtime/stop", json!({"threadId": thread}));
        (usable && hung_up.is_ok()).then_some(self)
    }
}
