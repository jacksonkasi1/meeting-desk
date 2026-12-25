//! A running program that is spoken to in lines of JSON.

use crate::folder::Folder;
use md_types::*;
use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Child as Process, ChildStdin, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

/// How soon a cancelled question is noticed.
const NOTICE: Duration = Duration::from_millis(50);
/// No answer has lines this long.
const LONGEST_LINE: u64 = 16 << 20;
/// For programs that were installed as scripts.
const PATH: &str = "/opt/homebrew/bin:/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin";

pub struct Child {
    process: Process,
    stdin: Option<ChildStdin>,
    lines: Receiver<String>,
    /// Goes after the program has ended.
    _folder: Folder,
}

/// With nothing of our own environment, where a key could change whose
/// account is used.
fn command(program: &Path, folder: &Folder) -> Command {
    let mut command = Command::new(program);
    command.env_clear();
    for name in ["HOME", "USER", "LOGNAME"] {
        if let Some(value) = std::env::var_os(name) {
            command.env(name, value);
        }
    }
    command
        .env("PATH", PATH)
        .env("LANG", "en_US.UTF-8")
        .env("TMPDIR", folder.path())
        .stderr(Stdio::null())
        .process_group(0);
    command
}

fn end(process: &mut Process) {
    if let Ok(pid) = i32::try_from(process.id()) {
        // SAFETY: the group was made for this child, which is not waited for
        // yet, so its number cannot belong to anyone else.
        unsafe { libc::kill(-pid, libc::SIGKILL) };
    }
    let _ = process.wait();
}

impl Child {
    /// `work` is the folder the program is started in, inside `folder`.
    pub fn start(program: &Path, args: &[String], folder: Folder, work: &str) -> Result<Self> {
        let mut process = command(program, &folder)
            .args(args)
            .current_dir(folder.path().join(work))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|_| no_start())?;
        let stdin = process.stdin.take();
        let stdout = process.stdout.take();
        let (to, lines) = sync_channel(256);
        std::thread::spawn(move || {
            let Some(stdout) = stdout else { return };
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.by_ref().take(LONGEST_LINE).read_line(&mut line) {
                    Ok(read) if read > 0 && to.send(line).is_ok() => {}
                    _ => return,
                }
            }
        });
        Ok(Self {
            process,
            stdin,
            lines,
            _folder: folder,
        })
    }

    pub fn send(&mut self, message: &Value) -> Result<()> {
        let sent = self.stdin.as_mut().is_some_and(|stdin| {
            let line = format!("{message}\n");
            stdin.write_all(line.as_bytes()).is_ok() && stdin.flush().is_ok()
        });
        sent.then_some(()).ok_or_else(ended)
    }

    /// The next message. Lines that are none are skipped.
    pub fn next(&mut self, cancel: &CancelToken, until: Instant) -> Result<Value> {
        loop {
            cancel.check()?;
            match self.lines.recv_timeout(NOTICE) {
                Ok(line) => {
                    if let Ok(message) = serde_json::from_str(&line) {
                        return Ok(message);
                    }
                }
                Err(RecvTimeoutError::Disconnected) => return Err(ended()),
                Err(RecvTimeoutError::Timeout) if Instant::now() >= until => {
                    return Err(AppError::new(
                        ErrorCode::Network,
                        "The online model took too long to answer.",
                    )
                    .with_action("Try again, or choose another model."))
                }
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        end(&mut self.process);
    }
}

/// Runs a short command to its end. Returns whether it went well, and what it
/// wrote.
pub fn run(program: &Path, args: &[&str], limit: Duration) -> Result<(bool, String)> {
    let folder = Folder::new()?;
    let mut process = command(program, &folder)
        .args(args)
        .current_dir(folder.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|_| no_start())?;
    let stdout = process.stdout.take();
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        if let Some(stdout) = stdout {
            let _ = stdout.take(LONGEST_LINE).read_to_string(&mut text);
        }
        text
    });
    let until = Instant::now() + limit;
    loop {
        match process.try_wait() {
            Ok(Some(status)) => {
                return Ok((status.success(), reader.join().unwrap_or_default()));
            }
            Ok(None) if Instant::now() < until => std::thread::sleep(NOTICE),
            _ => {
                end(&mut process);
                return Err(ended());
            }
        }
    }
}

fn no_start() -> AppError {
    AppError::new(ErrorCode::Network, "The online model could not be started.")
        .with_action("Open AI Models to see whether its app is ready.")
}

fn ended() -> AppError {
    AppError::new(ErrorCode::Network, "The online model stopped answering.")
        .with_action("Check the internet connection, or choose another model.")
}
