//! Finds out who said a line after its words were shown. It has a thread of
//! its own and is given only as many lines as it can keep up with, so words
//! never wait for it. Voice prints stay in this thread's memory.

use super::page::Page;
use super::parts::{self, Part};
use super::voices::{Said, Voices};
use crate::reader::ms_to_samples;
use crate::speakers::Side;
use crate::Providers;
use md_types::*;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::thread::Scope;
use zeroize::Zeroizing;

/// Lines that may wait. More are left without a speaker.
const WAITING: usize = 3;
/// Enough to characterise a voice.
const MOST_MS: i64 = 8_000;
const FAILURES: u32 = 3;

/// One settled line.
pub struct Spoken {
    pub line: u32,
    pub side: Side,
    /// The line before, if this one goes on without a pause.
    pub goes_on: Option<u32>,
    /// Meeting time of the first sample.
    pub start_ms: i64,
    /// Silent where nobody speaks.
    pub pcm: Zeroizing<Vec<i16>>,
    /// Timed from the first sample. Empty if the model gives no times.
    pub words: Vec<Word>,
}

struct Job {
    spoken: Spoken,
    /// Lines that turned out to be the person at the Mac.
    yours: Vec<u32>,
}

/// Where the preview hands over its lines.
pub struct Speakers {
    /// None once voices cannot be told apart.
    jobs: Option<SyncSender<Job>>,
    yours: Vec<u32>,
}

impl Speakers {
    /// Ends when this is dropped, or soon after `cancel`.
    pub fn start<'s>(
        scope: &'s Scope<'s, '_>,
        providers: &'s dyn Providers,
        model: &'s str,
        page: &'s Page,
        cancel: &'s CancelToken,
    ) -> Self {
        let (jobs, waiting) = sync_channel(WAITING);
        let thread = std::thread::Builder::new()
            .name("live-speakers".into())
            .spawn_scoped(scope, move || {
                if let Err(e) = listen(&waiting, providers, model, page, cancel) {
                    if !cancel.is_cancelled() && e.code != ErrorCode::ModelMissing {
                        log::warn!("live voices stopped: {:?}", e.code);
                    }
                }
            });
        Self {
            jobs: thread.ok().map(|_| jobs),
            yours: vec![],
        }
    }

    /// For one person alone: nobody asks who spoke.
    pub fn none() -> Self {
        Self {
            jobs: None,
            yours: vec![],
        }
    }

    /// Whether there is any use in handing over a line.
    pub fn listens(&self) -> bool {
        self.jobs.is_some()
    }

    pub fn said(&mut self, spoken: Spoken) {
        let Some(jobs) = &self.jobs else { return };
        let yours = std::mem::take(&mut self.yours);
        match jobs.try_send(Job { spoken, yours }) {
            Ok(()) => {}
            Err(TrySendError::Full(job)) => self.yours = job.yours,
            Err(TrySendError::Disconnected(_)) => self.jobs = None,
        }
    }

    pub fn are_yours(&mut self, lines: Vec<u32>) {
        self.yours.extend(lines);
    }
}

fn listen(
    jobs: &Receiver<Job>,
    providers: &dyn Providers,
    model: &str,
    page: &Page,
    cancel: &CancelToken,
) -> Result<()> {
    if !providers.knows_voices(model) {
        return Ok(());
    }
    let mut embedder = providers.embedder(model)?;
    let scale = providers.voice_scale(model);
    let mut voices = Voices::new(scale);
    let mut failures = 0;
    let result = loop {
        // Ends with the preview, which holds the other end.
        let Ok(job) = jobs.recv() else { break Ok(()) };
        if let Err(e) = cancel.check() {
            break Err(e);
        }
        voices.forget(&job.yours);
        match find(&job.spoken, embedder.as_mut(), scale, cancel) {
            Ok(parts) => {
                failures = 0;
                name(job.spoken, parts, &mut voices, page);
            }
            Err(e) => {
                failures += 1;
                if cancel.is_cancelled() || failures >= FAILURES {
                    break Err(e);
                }
            }
        }
    };
    embedder.unload();
    result
}

fn find(
    spoken: &Spoken,
    embedder: &mut dyn SpeakerEmbeddingProvider,
    scale: VoiceScale,
    cancel: &CancelToken,
) -> Result<Vec<Part>> {
    let mut found = vec![];
    for piece in parts::pieces(&spoken.pcm) {
        let end = piece.end.min(piece.start + MOST_MS);
        let pcm = &spoken.pcm[ms_to_samples(piece.start)..ms_to_samples(end)];
        let print = embedder.embed(pcm, cancel)?;
        found.push((piece, print));
    }
    Ok(parts::join(found, scale))
}

/// Shows who said each part.
fn name(spoken: Spoken, parts: Vec<Part>, voices: &mut Voices, page: &Page) {
    if parts.len() > 1 {
        // Without a line for each of them, nobody is named.
        if parts.len() > parts::MOST as usize {
            return;
        }
        let Some(texts) = parts::texts(&parts, &spoken.words) else {
            return;
        };
        let starts = parts.iter().map(|p| spoken.start_ms + p.span.start);
        if !page.divide(spoken.line, starts.zip(texts).collect()) {
            return;
        }
    }
    let mut goes_on = spoken.goes_on;
    for (line, part) in (spoken.line..).zip(parts) {
        let said = Said {
            line,
            side: spoken.side,
            ms: part.speech_ms,
            goes_on: goes_on.take(),
        };
        let changed: Vec<_> = voices
            .add(&said, part.print)
            .into_iter()
            .map(|(line, number)| (line, LiveSpeaker::Voice { number }))
            .collect();
        page.speakers(&changed);
    }
}
