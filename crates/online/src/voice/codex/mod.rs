//! The live voice of Codex as a speech model. It hears sound as fast as it is
//! spoken and sends the words back about a second later, so it suits
//! live words and dictation. To read a recording again takes about as long as
//! the recording. Who speaks is found out on this Mac, as always.

mod call;
mod link;
mod opus;
mod pace;
mod spare;

use crate::codex::Codex;
use crate::provider::signed_out;
use crate::{find, not_installed};
use call::Call;
use md_types::*;
pub use spare::keep as keep_ready;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use zeroize::Zeroizing;

const APP: OnlineApp = OnlineApp::Codex;
const LONGEST_WAIT: Duration = Duration::from_millis(4500);
/// With more than this still to be sent, a line cut in mid-speech is not
/// waited for: its last words go to the next line instead.
const BEHIND_MS: u64 = 1500;
const HEARD_MS: usize = SAMPLE_RATE as usize / 1000;

pub fn provider() -> Result<Box<dyn SpeechToTextProvider>> {
    let program = find::program(APP).ok_or_else(|| not_installed(APP))?;
    Ok(Box::new(LiveVoice::new(program)))
}

struct LiveVoice {
    descriptor: ModelDescriptor,
    program: PathBuf,
    codex: Option<Codex>,
    call: Option<Call>,
    /// Samples of the open line that were given to the call.
    given: usize,
    /// Its words from a call that has ended.
    before: Zeroizing<String>,
}

impl LiveVoice {
    fn new(program: PathBuf) -> Self {
        Self {
            descriptor: ModelDescriptor {
                id: VoiceService::Codex.model_id().into(),
                name: "Codex live voice".into(),
                version: String::new(),
                purpose: ModelPurpose::SpeechToText,
                runtime: "online".into(),
                languages: vec!["multilingual".into()],
                platforms: vec![],
                memory_bytes: 0,
                gpu: false,
                word_timestamps: false,
                license: String::new(),
                files: vec![],
                bundled: false,
                recommended: false,
                maker: "OpenAI".into(),
                summary: String::new(),
                speed: None,
                accuracy: Default::default(),
                live: true,
                phrase_by_phrase: false,
            },
            program,
            codex: None,
            call: None,
            given: 0,
            before: Zeroizing::default(),
        }
    }

    /// The running call, or a new one.
    fn call(&mut self, options: &TranscribeOptions, cancel: &CancelToken) -> Result<&Call> {
        if let Some(over) = self.call.take_if(|c| c.is_over()) {
            self.before.push_str(&over.wire.state().heard);
            // No word goes on in another call.
            if self.before.ends_with(|c: char| !c.is_whitespace()) {
                self.before.push(' ');
            }
            self.codex = over.end();
        }
        let call = match self.call.take() {
            Some(call) => call,
            None => {
                let hint = hint(options);
                let waiting = self.codex.take().or_else(|| match cfg!(test) {
                    true => None,
                    false => spare::take(),
                });
                match waiting.map(|codex| Call::start(codex, &hint, cancel)) {
                    Some(Ok(call)) => call,
                    // It may have waited too long, or been replaced by an
                    // update. A new one says what is really wrong.
                    Some(Err(e)) if e.code != signed_out(APP).code && !cancel.is_cancelled() => {
                        self.new_call(&hint, cancel)?
                    }
                    Some(Err(e)) => return Err(e),
                    None => self.new_call(&hint, cancel)?,
                }
            }
        };
        Ok(self.call.insert(call))
    }

    fn new_call(&self, hint: &str, cancel: &CancelToken) -> Result<Call> {
        let codex = Codex::before_plan_is_known(&self.program)?;
        Call::start(codex, hint, cancel)
    }

    /// Gives what is new of the open line.
    fn give(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<()> {
        // A call may have ended by itself a moment ago: once more is enough.
        for _ in 0..2 {
            if self.call(options, cancel)?.wire.give(pcm) {
                self.given += pcm.len();
                return Ok(());
            }
            if !self.call.as_ref().is_some_and(Call::is_over) {
                break;
            }
        }
        Err(
            AppError::new(ErrorCode::Network, "Codex's live voice cannot keep up.").with_action(
                "Check the internet connection, or choose the speech model on this Mac.",
            ),
        )
    }

    fn so_far(&self) -> String {
        let heard = self.call.as_ref().map(|c| c.wire.state().heard.clone());
        let heard = Zeroizing::new(heard.unwrap_or_default());
        tidy(&format!("{}{}", *self.before, *heard))
    }

    /// Waits for the words of what was given.
    fn wait(&self, quiet: bool, cancel: &CancelToken) -> Result<()> {
        let Some(call) = &self.call else {
            return Ok(());
        };
        let mut state = call.wire.state();
        if !quiet && state.waiting_ms() > BEHIND_MS {
            return Ok(());
        }
        let sending = Duration::from_millis(state.waiting_ms());
        let until = Instant::now() + sending + LONGEST_WAIT;
        while !state.over && Instant::now() < until {
            cancel.check()?;
            if state.is_complete() || state.is_lost_in_noise() {
                break;
            }
            state = call.wire.wait(state);
        }
        Ok(())
    }

    /// The words of the line, which ends with them.
    fn take_line(&mut self) -> String {
        let mut heard = Zeroizing::default();
        if let Some(call) = &self.call {
            // At once, so that nothing arrives in between and is lost.
            let mut state = call.wire.state();
            heard = Zeroizing::new(std::mem::take(&mut state.heard));
            state.line_ends(!heard.is_empty() || !self.before.is_empty());
            state.cut = heard
                .chars()
                .next_back()
                .is_some_and(|c| !c.is_whitespace());
        }
        let text = tidy(&format!("{}{}", *self.before, *heard));
        self.given = 0;
        self.before = Zeroizing::default();
        text
    }
}

/// Which words to expect. It is only advice, but it helps.
fn hint(options: &TranscribeOptions) -> String {
    let languages = match &options.language {
        Some(language) => vec![language.clone()],
        None => options.candidate_languages.clone(),
    };
    let mut hint = String::new();
    if !languages.is_empty() {
        hint += &format!(" Languages spoken: {}.", languages.join(", "));
    }
    if !options.hints.is_empty() {
        let names: Vec<_> = options.hints.iter().take(50).map(String::as_str).collect();
        hint += &format!(" Names that may be said: {}.", names.join(", "));
    }
    hint
}

/// The end of the sentence before arrives together with the next word.
fn tidy(heard: &str) -> String {
    let ends = |c: char| c.is_whitespace() || ".,;:!?…।。、".contains(c);
    heard.trim_start_matches(ends).trim_end().to_owned()
}

/// Whether nobody speaks in the last 100 ms, compared with the rest.
fn ends_quietly(pcm: &[i16]) -> bool {
    let loud = |pcm: &[i16]| {
        let sum: f64 = pcm.iter().map(|s| f64::from(*s).powi(2)).sum();
        (sum / pcm.len().max(1) as f64).sqrt()
    };
    let end = &pcm[pcm.len().saturating_sub(100 * HEARD_MS)..];
    loud(end) < loud(pcm) / 4.0
}

impl ModelProvider for LiveVoice {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.descriptor
    }

    fn load(&mut self) -> Result<()> {
        let options = TranscribeOptions::default();
        self.call(&options, &CancelToken::default()).map(|_| ())
    }

    fn unload(&mut self) {
        self.take_line();
        let ended = self.call.take().and_then(Call::end);
        if let Some(codex) = ended.or_else(|| self.codex.take()) {
            spare::put(codex);
        }
    }

    fn health(&self) -> Health {
        match &self.call {
            Some(call) if call.is_usable() => Health::Loaded,
            _ => Health::Unloaded,
        }
    }
}

impl SpeechToTextProvider for LiveVoice {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        if pcm.iter().all(|s| *s == 0) {
            // Only to see whether it works.
            if let Some(call) = self.call.as_ref().filter(|c| !c.is_usable()) {
                call.wire.end();
            }
            self.call(options, cancel)?;
            return Ok(vec![]);
        }
        // Given as a whole, as from a finished recording: all of it is waited
        // for. A line that was followed ends at once, so that nobody who goes
        // on talking is held up, and late words are its rest.
        let whole = self.given == 0;
        if whole {
            // Nobody asks for the rest of a window of a finished recording,
            // so words that came late for it open this one.
            let late = self.rest_of_line().unwrap_or_default();
            self.before.push_str(&Zeroizing::new(late));
        }
        let new = &pcm[self.given.min(pcm.len())..];
        self.give(new, options, cancel)?;
        if whole || self.so_far().is_empty() {
            self.wait(whole || ends_quietly(pcm), cancel)?;
        }
        let text = self.take_line();
        if text.is_empty() {
            return Ok(vec![]);
        }
        Ok(vec![SpeechSegment {
            start_ms: 0,
            end_ms: (pcm.len() / HEARD_MS) as i64,
            text,
            language: options.language.clone(),
            words: vec![],
            no_speech_probability: 0.0,
            confidence: 1.0,
        }])
    }

    fn listen(
        &mut self,
        pcm: &[i16],
        options: &TranscribeOptions,
        new_line: bool,
        cancel: &CancelToken,
    ) -> Result<Option<String>> {
        if new_line {
            // Late words of the line before stay: they open this one.
            self.given = 0;
        }
        self.give(pcm, options, cancel)?;
        Ok(Some(self.so_far()))
    }

    fn rest_of_line(&mut self) -> Option<String> {
        let mut state = self.call.as_ref()?.wire.state();
        Some(std::mem::take(&mut state.rest)).filter(|rest| !rest.is_empty())
    }

    fn finish_words(&mut self, cancel: &CancelToken) -> Result<()> {
        self.wait(true, cancel)?;
        if let Some(call) = &self.call {
            call.wire.state().ends_here();
        }
        Ok(())
    }

    fn forget_words(&mut self) {
        drop(Zeroizing::new(self.take_line()));
        if let Some(call) = &self.call {
            call.wire.state().forget();
        }
    }

    fn may_repeat(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests;
