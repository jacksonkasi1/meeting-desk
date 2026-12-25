//! The child process that runs one model: it loads it, answers requests one at
//! a time and exits when its input closes. A runtime supplies the [`Engine`].

pub mod audio;
pub mod fluid;
pub mod gguf;
pub mod hints;
pub mod language;
pub mod protocol;
pub mod sandbox;
pub mod wiped;

use md_types::{AppError, Result};
use protocol::{read_frame, write_frame, Envelope, Frame, LoadSpec, Request, Response, Task};
use std::fs::File;
use std::os::fd::FromRawFd;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::OnceLock;

/// Sends a response ahead of the reply to the same request.
pub type Send<'a> = dyn FnMut(Response) -> Result<()> + 'a;

/// A loaded model.
pub trait Engine {
    fn run(&mut self, task: Task, pcm: &[i16]) -> Result<Response>;
    /// For runtimes that can send something before they are done. An error of
    /// `send` means that nobody listens any more.
    fn run_live(&mut self, task: Task, pcm: &[i16], _send: &mut Send<'_>) -> Result<Response> {
        self.run(task, pcm)
    }
    /// Whether the model really runs on the GPU.
    fn gpu(&self) -> bool {
        false
    }
    /// Weights used straight from the file, which the system does not count as
    /// memory of the process.
    fn mapped_bytes(&self) -> u64 {
        0
    }
    /// Of a language model: what a prompt and its answer may have together.
    fn context_tokens(&self) -> u32 {
        0
    }
}

// Process-wide because whisper.cpp's abort callback is a plain C function and
// the process serves exactly one request at a time.
static CURRENT: AtomicU64 = AtomicU64::new(0);
static CANCELLED: AtomicU64 = AtomicU64::new(0);

pub fn cancelled() -> bool {
    let current = CURRENT.load(Ordering::Acquire);
    current != 0 && CANCELLED.load(Ordering::Acquire) == current
}

/// Called from the input thread after a cancellation has been noted, for
/// runtimes that cannot call [`cancelled`] themselves.
static ON_CANCEL: OnceLock<fn()> = OnceLock::new();

pub fn on_cancel(hook: fn()) {
    let _ = ON_CANCEL.set(hook);
}

/// Loads the one model of this process.
pub type Load = fn(&LoadSpec) -> Result<Box<dyn Engine>>;

/// What a worker executable can do.
#[derive(Clone, Copy)]
pub struct Hooks {
    /// Turns off the runtime's own logging.
    pub quiet: fn(),
    /// Compiles the GPU code. This happens before the process is confined and
    /// before it has seen a model or any audio, because the system keeps the
    /// result in a file. Without that every start takes about 8 s longer.
    pub warm_gpu: fn(),
    /// Whether models are Core ML packages, which need files while loading.
    pub core_ml: bool,
    pub load: Load,
}

/// Serves requests until the input closes. Call it first in `main` when the
/// process was started with `--inference-worker`.
pub fn serve(hooks: Hooks) -> ! {
    let mut out = match claim_stdout() {
        Ok(out) => out,
        Err(_) => exit(70),
    };
    lower_priority_and_disable_core_dumps();
    (hooks.quiet)();

    let requests = read_requests();
    let mut engine: Option<Box<dyn Engine>> = None;
    while let Ok(frame) = requests.recv() {
        let id = frame.envelope.id;
        CURRENT.store(id, Ordering::Release);
        let mut send = |body| {
            let early = Envelope {
                id,
                body,
                peak_bytes: 0,
            };
            let sent = write_frame(&mut out, &early, &[]);
            wipe(early.body);
            sent.map_err(|_| AppError::internal("The application has gone"))
        };
        let body = answer(&hooks, &mut engine, frame, &mut send).unwrap_or_else(Response::Failed);
        CURRENT.store(0, Ordering::Release);
        let reply = Envelope {
            id,
            body,
            peak_bytes: peak_footprint() + engine.as_ref().map_or(0, |e| e.mapped_bytes()),
        };
        if write_frame(&mut out, &reply, &[]).is_err() {
            exit(74);
        }
        wipe(reply.body);
    }
    exit(0)
}

fn answer(
    hooks: &Hooks,
    engine: &mut Option<Box<dyn Engine>>,
    frame: Frame<Request>,
    send: &mut Send<'_>,
) -> Result<Response> {
    match (frame.envelope.body, engine) {
        (Request::Load(spec), slot @ None) => {
            // Also for models that stay off the GPU: their runtime may still
            // look for one while loading, and would compile the code again in
            // the sandbox, where the result cannot be kept.
            (hooks.warm_gpu)();
            sandbox::enter(&spec.dir, hooks.core_ml)?;
            let loaded = (hooks.load)(&spec)?;
            sandbox::seal()?;
            let answer = Response::Loaded {
                gpu: loaded.gpu(),
                context_tokens: loaded.context_tokens(),
            };
            *slot = Some(loaded);
            Ok(answer)
        }
        (Request::Warm, None) => {
            (hooks.warm_gpu)();
            Ok(Response::Warmed)
        }
        (Request::Run(task), Some(engine)) => {
            let result = engine.run_live(task, &frame.pcm, send);
            // A native abort surfaces as some other failure.
            if cancelled() {
                return Err(AppError::cancelled());
            }
            result
        }
        _ => Err(AppError::internal("Unexpected message order")),
    }
}

/// Reads on its own thread so cancellation and a closed pipe are noticed while
/// a model is running.
fn read_requests() -> Receiver<Frame<Request>> {
    let (sender, receiver) = sync_channel(1);
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        loop {
            match read_frame::<Request>(&mut input) {
                Ok(Some(frame)) => match frame.envelope.body {
                    Request::Cancel => {
                        CANCELLED.store(frame.envelope.id, Ordering::Release);
                        if let Some(hook) = ON_CANCEL.get() {
                            hook();
                        }
                    }
                    _ => {
                        if sender.send(frame).is_err() {
                            exit(70);
                        }
                    }
                },
                Ok(None) => exit(0),
                Err(_) => exit(65),
            }
        }
    });
    receiver
}

/// Keeps the pipe to the host for ourselves and points fd 1 at /dev/null, so
/// nothing a native library prints can corrupt a message or leak text.
fn claim_stdout() -> std::io::Result<File> {
    // SAFETY: plain descriptor calls on descriptors this process owns.
    unsafe {
        let private = libc::fcntl(1, libc::F_DUPFD_CLOEXEC, 3);
        let null = libc::open(c"/dev/null".as_ptr(), libc::O_WRONLY | libc::O_CLOEXEC);
        if private < 0 || null < 0 || libc::dup2(null, 1) < 0 || libc::dup2(null, 2) < 0 {
            return Err(std::io::Error::last_os_error());
        }
        libc::close(null);
        Ok(File::from_raw_fd(private))
    }
}

fn lower_priority_and_disable_core_dumps() {
    // SAFETY: both calls only affect this process.
    unsafe {
        libc::setpriority(libc::PRIO_PROCESS, 0, 10);
        let none = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        libc::setrlimit(libc::RLIMIT_CORE, &none);
    }
}

/// Skips C++ static destructors: Metal asserts in them while a model is loaded.
fn exit(code: i32) -> ! {
    // SAFETY: ends the process; the kernel reclaims everything.
    unsafe { libc::_exit(code) }
}

fn peak_footprint() -> u64 {
    usage().map_or(0, |u| u.ri_lifetime_max_phys_footprint)
}

/// Memory of this process now, that of the GPU included. 0 when unknown.
pub fn footprint() -> u64 {
    usage().map_or(0, |u| u.ri_phys_footprint)
}

fn usage() -> Option<libc::rusage_info_v4> {
    // SAFETY: the kernel fills a zeroed struct of the matching flavour.
    unsafe {
        let mut info: libc::rusage_info_v4 = std::mem::zeroed();
        let ok = libc::proc_pid_rusage(
            libc::getpid(),
            libc::RUSAGE_INFO_V4,
            (&mut info as *mut libc::rusage_info_v4).cast(),
        );
        (ok == 0).then_some(info)
    }
}

/// The process outlives a request, so text and voice prints are cleared.
fn wipe(response: Response) {
    use zeroize::Zeroize;
    match response {
        Response::Segments(segments) => {
            for mut segment in segments {
                segment.text.zeroize();
                segment
                    .words
                    .iter_mut()
                    .for_each(|word| word.text.zeroize());
            }
        }
        Response::Line(Some(mut text)) => text.zeroize(),
        Response::Embedding(Some(mut values)) => values.zeroize(),
        Response::Meanings(mut vectors) => vectors.zeroize(),
        _ => {}
    }
}
