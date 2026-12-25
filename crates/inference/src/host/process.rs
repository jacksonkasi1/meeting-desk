//! One worker process and one conversation with it.

use crate::protocol::{read_frame, write_frame, Envelope, Frame, Request, Response, Task};
use md_types::{AppError, CancelToken, ErrorCode, Result};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

const POLL: Duration = Duration::from_millis(20);
/// How long a model may take to stop by itself before the process is killed.
/// Together with the kill this keeps cancellation within about a second.
const CANCEL_GRACE: Duration = Duration::from_millis(800);

pub struct Process {
    child: Child,
    input: ChildStdin,
    replies: Receiver<Frame<Response>>,
    next_id: u64,
    pub peak_bytes: u64,
}

/// Receives the text so far.
pub type Partial<'a> = dyn FnMut(&str) + 'a;

pub enum Failure {
    /// The worker answered with an error and is still usable.
    Answered(AppError),
    /// Cancelled. `usable` tells whether the worker stopped by itself.
    Cancelled { usable: bool },
    /// It died, broke the protocol or ran past the deadline.
    Lost,
}

pub fn crashed() -> AppError {
    AppError::new(
        ErrorCode::WorkerCrashed,
        "The AI model stopped unexpectedly",
    )
    .with_action("Try again. If it keeps happening, choose a smaller model")
}

impl Process {
    pub fn spawn(exe: &Path) -> Result<Self> {
        let mut child = Command::new(exe)
            .arg("--inference-worker")
            .env_clear()
            .current_dir("/")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            // Native errors and panics can quote what they were working on.
            .stderr(Stdio::null())
            .spawn()
            .map_err(|_| AppError::internal("The AI worker could not be started"))?;
        let (Some(input), Some(mut output)) = (child.stdin.take(), child.stdout.take()) else {
            return Err(AppError::internal("The AI worker could not be started"));
        };
        let (sender, replies) = sync_channel(1);
        // Ends when the pipe closes, which killing the child guarantees.
        std::thread::spawn(move || {
            while let Ok(Some(frame)) = read_frame::<Response>(&mut output) {
                if sender.send(frame).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            replies,
            next_id: 0,
            peak_bytes: 0,
        })
    }

    pub fn id(&self) -> u32 {
        self.child.id()
    }

    pub fn is_running(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }

    /// Sends one request and waits. What comes before the reply goes to
    /// `partial`; without that it is a fault. After `Lost` or an unusable cancellation
    /// the process has been killed.
    pub fn call(
        &mut self,
        body: Request,
        pcm: &[i16],
        deadline: Duration,
        cancel: &CancelToken,
        mut partial: Option<&mut Partial<'_>>,
    ) -> Result<Response, Failure> {
        self.next_id += 1;
        let id = self.next_id;
        // The others do not check for cancellation while they run.
        let can_stop = matches!(
            &body,
            Request::Run(
                Task::Transcribe(_) | Task::Write(_) | Task::CountTokens(_) | Task::Meanings { .. }
            )
        );
        let request = Envelope {
            id,
            body,
            peak_bytes: 0,
        };
        let end = Instant::now() + deadline;
        let mut grace_end: Option<Instant> = None;

        let Self {
            child,
            input,
            replies,
            ..
        } = self;
        // The write blocks if the worker hangs, so it gets its own thread;
        // killing the child releases it.
        let outcome = std::thread::scope(|scope| {
            let mut writer = Some(scope.spawn(move || {
                let written = write_frame(input, &request, pcm);
                (input, written)
            }));
            loop {
                match replies.recv_timeout(POLL) {
                    Ok(frame) if frame.envelope.id == id => {
                        match (&frame.envelope.body, &mut partial) {
                            (Response::Partial(text), Some(partial)) => {
                                if !cancel.is_cancelled() {
                                    partial(text);
                                }
                            }
                            (Response::Partial(_), None) => break,
                            _ => return Ok(frame.envelope),
                        }
                    }
                    Ok(_) | Err(RecvTimeoutError::Disconnected) => break,
                    Err(RecvTimeoutError::Timeout) => {}
                }
                let now = Instant::now();
                if cancel.is_cancelled() && grace_end.is_none() {
                    grace_end = Some(
                        now + if can_stop {
                            CANCEL_GRACE
                        } else {
                            Duration::ZERO
                        },
                    );
                    let written = writer.as_ref().is_some_and(|w| w.is_finished());
                    if let Some((input, Ok(()))) = writer
                        .take_if(|_| can_stop && written)
                        .and_then(|w| w.join().ok())
                    {
                        let stop = Envelope {
                            id,
                            body: Request::Cancel,
                            peak_bytes: 0,
                        };
                        let _ = write_frame(input, &stop, &[]);
                    }
                }
                if grace_end.is_some_and(|t| now >= t) || now >= end {
                    break;
                }
            }
            let _ = child.kill();
            let _ = child.wait();
            Err(if grace_end.is_some() {
                Failure::Cancelled { usable: false }
            } else {
                Failure::Lost
            })
        });

        let envelope = outcome?;
        self.peak_bytes = self.peak_bytes.max(envelope.peak_bytes);
        match envelope.body {
            _ if cancel.is_cancelled() => Err(Failure::Cancelled { usable: true }),
            Response::Failed(error) => Err(Failure::Answered(error)),
            response => Ok(response),
        }
    }
}

impl Drop for Process {
    /// Killing is the quickest way to give all memory back.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
