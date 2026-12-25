//! A worker shared by every provider of the same model, so a model is in
//! memory at most once. Requests to it are served one at a time.

use super::process::{crashed, Failure, Partial, Process};
use crate::protocol::{LoadSpec, Request, Response, Task};
use md_types::{AppError, CancelToken, ErrorCode, Health, Result, SAMPLE_RATE};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::time::Duration;

const LOAD_DEADLINE: Duration = Duration::from_secs(180);

/// Checks that the model can be used now and says how to load it.
pub type Prepare = Box<dyn Fn() -> Result<LoadSpec> + Send + Sync>;

pub struct Shared {
    exe: PathBuf,
    prepare: Prepare,
    /// Providers that want the model loaded.
    users: AtomicUsize,
    process: Mutex<Option<Process>>,
    // Copies readable while a request holds the lock.
    health: AtomicU8,
    pid: AtomicU64,
    peak_bytes: AtomicU64,
    /// Stays when the model is unloaded: it is the same after the next load.
    context_tokens: AtomicU32,
}

const UNLOADED: u8 = 0;
const LOADED: u8 = 1;
const FAILED: u8 = 2;

impl Shared {
    pub fn new(exe: PathBuf, prepare: Prepare) -> Self {
        Self {
            exe,
            prepare,
            users: AtomicUsize::new(0),
            process: Mutex::new(None),
            health: AtomicU8::new(UNLOADED),
            pid: AtomicU64::new(0),
            peak_bytes: AtomicU64::new(0),
            context_tokens: AtomicU32::new(0),
        }
    }

    pub fn health(&self) -> Health {
        // An idle worker may have been killed by the system since.
        if let Ok(mut process) = self.process.try_lock() {
            if process.as_mut().is_some_and(|p| !p.is_running()) {
                self.discard(&mut process, FAILED);
            }
        }
        match self.health.load(Ordering::Acquire) {
            LOADED => Health::Loaded,
            FAILED => Health::Failed,
            _ => Health::Unloaded,
        }
    }

    /// Process id and peak memory while loaded.
    pub fn stats(&self) -> Option<(u32, u64)> {
        (self.health() == Health::Loaded).then(|| {
            (
                self.pid.load(Ordering::Acquire) as u32,
                self.peak_bytes.load(Ordering::Acquire),
            )
        })
    }

    /// 0 until a language model has been loaded once.
    pub fn context_tokens(&self) -> u32 {
        self.context_tokens.load(Ordering::Acquire)
    }

    pub fn retain(&self) {
        self.users.fetch_add(1, Ordering::AcqRel);
    }

    pub fn release(&self) {
        if self.users.fetch_sub(1, Ordering::AcqRel) == 1 {
            let mut process = self.lock();
            // Someone may have started using it while we waited.
            if self.users.load(Ordering::Acquire) == 0 {
                self.discard(&mut process, UNLOADED);
            }
        }
    }

    /// Frees the memory now. Providers load the model again when needed.
    pub fn unload_if_idle(&self) -> Result<()> {
        match self.process.try_lock() {
            Ok(mut process) => {
                self.discard(&mut process, UNLOADED);
                Ok(())
            }
            Err(TryLockError::Poisoned(poisoned)) => {
                self.discard(&mut poisoned.into_inner(), UNLOADED);
                Ok(())
            }
            Err(TryLockError::WouldBlock) => Err(AppError::new(
                ErrorCode::InvalidState,
                "The model is in use right now",
            )
            .with_action("Wait for processing to finish or cancel it first")),
        }
    }

    pub fn load(&self, cancel: &CancelToken) -> Result<()> {
        let mut process = self.wait(cancel)?;
        self.ensure_loaded(&mut process, cancel)
    }

    pub fn run(&self, task: Task, pcm: &[i16], cancel: &CancelToken) -> Result<Response> {
        self.run_live(task, pcm, cancel, None)
    }

    /// `partial` receives the text so far, on this thread.
    pub fn run_live(
        &self,
        task: Task,
        pcm: &[i16],
        cancel: &CancelToken,
        partial: Option<&mut Partial<'_>>,
    ) -> Result<Response> {
        let mut process = self.wait(cancel)?;
        self.ensure_loaded(&mut process, cancel)?;
        let deadline = deadline(&task, pcm.len());
        let request = Request::Run(task);
        self.call(&mut process, request, pcm, deadline, cancel, partial)
    }

    fn ensure_loaded(&self, slot: &mut Option<Process>, cancel: &CancelToken) -> Result<()> {
        if slot.as_mut().is_some_and(Process::is_running) {
            return Ok(());
        }
        self.discard(slot, UNLOADED);
        let spec = (self.prepare)()?;
        let wants_gpu = spec.gpu;
        *slot = Some(Process::spawn(&self.exe)?);
        match self.call(slot, Request::Load(spec), &[], LOAD_DEADLINE, cancel, None) {
            Ok(Response::Loaded {
                gpu,
                context_tokens,
            }) => {
                if wants_gpu && !gpu {
                    log::warn!("the GPU is not available to the worker; using the CPU");
                }
                let pid = slot.as_ref().map_or(0, Process::id);
                self.pid.store(pid.into(), Ordering::Release);
                self.context_tokens.store(context_tokens, Ordering::Release);
                self.health.store(LOADED, Ordering::Release);
                Ok(())
            }
            Ok(_) => {
                self.discard(slot, FAILED);
                Err(crashed())
            }
            Err(error) => {
                let cancelled = error.code == ErrorCode::Cancelled;
                self.discard(slot, if cancelled { UNLOADED } else { FAILED });
                Err(error)
            }
        }
    }

    fn call(
        &self,
        slot: &mut Option<Process>,
        request: Request,
        pcm: &[i16],
        deadline: Duration,
        cancel: &CancelToken,
        partial: Option<&mut Partial<'_>>,
    ) -> Result<Response> {
        let process = slot.as_mut().ok_or_else(crashed)?;
        let result = process.call(request, pcm, deadline, cancel, partial);
        self.peak_bytes.store(process.peak_bytes, Ordering::Release);
        result.map_err(|failure| match failure {
            Failure::Answered(error) => error,
            Failure::Cancelled { usable } => {
                if !usable {
                    self.discard(slot, UNLOADED);
                }
                AppError::cancelled()
            }
            Failure::Lost => {
                log::warn!("an AI worker stopped unexpectedly");
                self.discard(slot, FAILED);
                crashed()
            }
        })
    }

    fn discard(&self, slot: &mut Option<Process>, health: u8) {
        *slot = None;
        self.health.store(health, Ordering::Release);
    }

    fn lock(&self) -> MutexGuard<'_, Option<Process>> {
        self.process.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for our turn, but not past a cancellation.
    fn wait(&self, cancel: &CancelToken) -> Result<MutexGuard<'_, Option<Process>>> {
        loop {
            cancel.check()?;
            match self.process.try_lock() {
                Ok(guard) => return Ok(guard),
                Err(TryLockError::Poisoned(poisoned)) => return Ok(poisoned.into_inner()),
                Err(TryLockError::WouldBlock) => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }
}

/// Far above any measured time, even without a GPU. It only catches hangs.
fn deadline(task: &Task, samples: usize) -> Duration {
    let audio = Duration::from_secs((samples / SAMPLE_RATE as usize) as u64);
    match task {
        Task::Transcribe(_) => Duration::from_secs(600),
        Task::DetectSpeech
        | Task::DetectLanguage(_)
        | Task::Listen { .. }
        | Task::Embed
        | Task::CountTokens(_) => Duration::from_secs(60) + audio,
        Task::Meanings { texts, .. } => Duration::from_secs(60 + 30 * texts.len() as u64),
        Task::Write(request) => {
            let reading = Duration::from_millis(20) * request.material.len() as u32;
            Duration::from_secs(300) + reading + Duration::from_secs(1) * request.max_tokens
        }
        Task::Diarize { .. } => Duration::from_secs(120) + audio * 4,
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::protocol::{write_frame, Envelope};
    use md_types::ModelPurpose;
    use std::os::unix::fs::PermissionsExt;
    use std::time::Instant;

    /// A worker that answers the load request and then runs `then`.
    pub fn fake_worker(dir: &tempfile::TempDir, then: &str) -> PathBuf {
        let mut reply = Vec::new();
        let loaded = Envelope {
            id: 1,
            body: Response::Loaded {
                gpu: false,
                context_tokens: 0,
            },
            peak_bytes: 5,
        };
        write_frame(&mut reply, &loaded, &[]).unwrap();
        std::fs::write(dir.path().join("loaded"), reply).unwrap();
        let exe = dir.path().join("worker");
        let script = format!(
            "#!/bin/sh\n/bin/cat '{}/loaded'\n{then}\n",
            dir.path().display()
        );
        std::fs::write(&exe, script).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o700)).unwrap();
        exe
    }

    fn fake(dir: &tempfile::TempDir, then: &str) -> Shared {
        let exe = fake_worker(dir, then);
        let spec = LoadSpec {
            runtime: "fake".into(),
            purpose: ModelPurpose::SpeechToText,
            dir: "/".into(),
            files: vec![],
            options: serde_json::Value::Null,
            gpu: false,
        };
        Shared::new(exe, Box::new(move || Ok(spec.clone())))
    }

    fn transcribe() -> Task {
        Task::Transcribe(Default::default())
    }

    #[test]
    fn crash_is_reported_and_the_next_call_restarts() {
        let dir = tempfile::tempdir().unwrap();
        // Reads a little of the audio, then dies like a native abort.
        let shared = fake(&dir, "/usr/bin/head -c 1000 >/dev/null; kill -ABRT $$");
        let cancel = CancelToken::default();
        shared.load(&cancel).unwrap();
        for _ in 0..2 {
            let error = shared
                .run(transcribe(), &[1; 480_000], &cancel)
                .unwrap_err();
            assert_eq!(error.code, ErrorCode::WorkerCrashed);
            assert_eq!(shared.health(), Health::Failed);
        }
        shared.load(&cancel).unwrap();
        assert_eq!(shared.health(), Health::Loaded);
    }

    #[test]
    fn a_hung_worker_is_cancelled_within_a_second() {
        let dir = tempfile::tempdir().unwrap();
        // Never reads its input, so the write of the audio blocks too.
        let shared = fake(&dir, "exec /bin/sleep 60");
        let cancel = CancelToken::default();
        shared.load(&cancel).unwrap();
        let stopper = cancel.clone();
        let started = Instant::now();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            stopper.cancel();
        });
        let error = shared
            .run(transcribe(), &[1; 480_000], &cancel)
            .unwrap_err();
        assert_eq!(error.code, ErrorCode::Cancelled);
        assert!(
            started.elapsed() < Duration::from_millis(1500),
            "{:?}",
            started.elapsed()
        );
        assert_eq!(shared.health(), Health::Unloaded);
    }

    #[test]
    fn a_worker_past_its_deadline_is_killed() {
        let dir = tempfile::tempdir().unwrap();
        let shared = fake(&dir, "exec /bin/sleep 60");
        let mut process = Process::spawn(&shared.exe).unwrap();
        let pcm = [0; 100];
        let limit = Duration::from_millis(300);
        let cancel = CancelToken::default();
        // Starting the program takes longer on a busy Mac; that is not tested.
        let start = Duration::from_secs(10);
        assert!(
            process
                .call(Request::Cancel, &pcm, start, &cancel, None)
                .is_ok(),
            "canned reply"
        );
        let late = process.call(Request::Run(Task::Embed), &pcm, limit, &cancel, None);
        assert!(matches!(late, Err(Failure::Lost)));
        assert!(!process.is_running());
    }

    #[test]
    fn noise_on_the_pipe_is_a_crash() {
        let dir = tempfile::tempdir().unwrap();
        let shared = fake(
            &dir,
            "echo 'a native library printed this'; exec /bin/sleep 60",
        );
        let cancel = CancelToken::default();
        let error = shared.run(transcribe(), &[1; 100], &cancel).unwrap_err();
        assert_eq!(error.code, ErrorCode::WorkerCrashed);
    }

    #[test]
    fn unloads_when_the_last_user_leaves() {
        let dir = tempfile::tempdir().unwrap();
        let shared = fake(&dir, "exec /bin/sleep 60");
        shared.retain();
        shared.retain();
        shared.load(&CancelToken::default()).unwrap();
        shared.release();
        assert_eq!(shared.health(), Health::Loaded);
        shared.release();
        assert_eq!(shared.health(), Health::Unloaded);
        assert!(shared.stats().is_none());
    }

    #[test]
    fn a_worker_killed_while_idle_is_noticed() {
        let dir = tempfile::tempdir().unwrap();
        let shared = fake(&dir, "exit 0");
        shared.load(&CancelToken::default()).unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(shared.health(), Health::Failed);
    }
}
