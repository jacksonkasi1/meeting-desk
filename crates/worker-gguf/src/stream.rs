//! One line of live speech. The model keeps what it has heard and is given
//! only the new sound, so words follow the voice and cost next to nothing.
//! Models that cannot do this say so, and the caller transcribes instead.

use md_types::{AppError, Result};
use md_worker_core::audio;
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::thread::JoinHandle;
use transcribe_cpp::{
    CancelToken, Model, ParakeetBufferedStreamOptions, ParakeetStreamOptions, RunOptions, Session,
    Stream, StreamExtension, StreamOptions,
};
use zeroize::{Zeroize, Zeroizing};

/// How far a model listens ahead before it writes, quickest first. Without a
/// wish models wait for about a second, for a little more accuracy than a
/// line needs that is replaced at the next pause.
fn quickest_first() -> [StreamOptions; 4] {
    let ahead = |frames| {
        StreamExtension::ParakeetStream(ParakeetStreamOptions {
            att_context_right: Some(frames),
        })
    };
    let steps = StreamExtension::ParakeetBuffered(ParakeetBufferedStreamOptions {
        left_ms: Some(5_600),
        chunk_ms: Some(320),
        right_ms: Some(240),
    });
    [Some(ahead(3)), Some(ahead(1)), Some(steps), None].map(|family| StreamOptions {
        family,
        ..Default::default()
    })
}

/// An open line. A stream borrows its session, so both live on one thread.
pub struct Line {
    sound: Option<SyncSender<Zeroizing<Vec<f32>>>>,
    text: Receiver<Result<String>>,
    thread: Option<JoinHandle<()>>,
    gain: f32,
}

impl Line {
    /// `heard` is the beginning of the line. It also sets the volume, which
    /// stays the same until the line ends.
    pub fn open(
        model: Model,
        language: Option<String>,
        heard: &[i16],
        stop: CancelToken,
    ) -> Result<Self> {
        let (sound, sounds) = sync_channel::<Zeroizing<Vec<f32>>>(1);
        let (texts, text) = sync_channel(1);
        let thread = std::thread::Builder::new()
            .name("live-line".into())
            .spawn(move || {
                let Ok(mut session) = model.session() else {
                    return;
                };
                session.set_cancel_token(&stop);
                let Some(mut stream) = begin(&mut session, language) else {
                    return;
                };
                while let Ok(sound) = sounds.recv() {
                    let said = stream.feed(&sound).map(|_| stream.text().full);
                    if texts.send(said.map_err(|_| failed())).is_err() {
                        return;
                    }
                }
            })
            .map_err(|_| failed())?;
        Ok(Self {
            sound: Some(sound),
            text,
            thread: Some(thread),
            gain: audio::gain_for(heard),
        })
    }

    /// The whole line so far.
    pub fn hear(&mut self, pcm: &[i16]) -> Result<String> {
        let mut samples = Zeroizing::new(Vec::with_capacity(pcm.len()));
        let gain = self.gain;
        samples.extend(
            pcm.iter()
                .map(|&s| (f32::from(s) / 32768.0 * gain).clamp(-1.0, 1.0)),
        );
        let sound = self.sound.as_ref().ok_or_else(failed)?;
        sound.send(samples).map_err(|_| failed())?;
        self.text.recv().map_err(|_| failed())?
    }
}

impl Drop for Line {
    /// Waits, because the model serves nothing else while a line is open.
    fn drop(&mut self) {
        self.sound = None;
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn begin(session: &mut Session, mut language: Option<String>) -> Option<Stream<'_>> {
    let run = RunOptions {
        language: language.clone(),
        ..Default::default()
    };
    language.zeroize();
    let fits = quickest_first()
        .into_iter()
        .find(|options| session.stream(&run, options).is_ok())?;
    session.stream(&run, &fits).ok()
}

fn failed() -> AppError {
    AppError::internal("The speech model could not follow this part")
}
