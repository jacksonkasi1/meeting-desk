//! The socket AI apps reach the meetings through. It exists only while a
//! person allows it, in a folder nobody else can open.

use crate::lines::{is_same_user, read_line, Line, MAX_ANSWER, MAX_REQUEST};
use crate::protocol::{self, News};
use crate::Desk;
use md_types::{AiAppsAccess, AppError, ConnectedAiApp, ErrorCode, Result};
use serde_json::Value;
use std::fs::{self, DirBuilder, Permissions};
use std::io::{BufReader, ErrorKind, Write};
use std::net::Shutdown;
use std::os::fd::AsRawFd;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Some AI apps start a helper for every conversation.
const MAX_CONNECTIONS: usize = 16;
/// Messages waiting to be sent on one connection. Further requests are not
/// read until there is room.
const MAX_UNSENT: usize = 4;
/// Requests of one connection that asked to be told about other tools.
const MAX_LISTENERS: usize = 4;
/// After this the app at the other end is taken to be stuck.
const SEND_TIME: Duration = Duration::from_secs(30);

/// Access for AI apps. Closed until [`AiApps::apply`] opens it.
#[derive(Clone)]
pub struct AiApps(Arc<Inner>);

struct Inner {
    folder: PathBuf,
    desk: Arc<dyn Desk>,
    /// Held while a tool runs, so that nothing runs on after access ended.
    access: RwLock<AiAppsAccess>,
    room: Mutex<Room>,
    /// One change of the access at a time.
    applying: Mutex<()>,
}

#[derive(Default)]
struct Room {
    /// Dropping it ends the thread that lets apps in. None while closed.
    door: Option<UnixStream>,
    connections: Vec<Connection>,
    /// Never goes back, so that no two connections are mistaken.
    entered: u32,
}

struct Connection {
    id: u32,
    stream: UnixStream,
    unsent: SyncSender<Value>,
    name: Option<String>,
    since_ms: i64,
    /// It uses a revision that is told about other tools unasked.
    earlier: bool,
    listeners: Vec<Value>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn failed(_: std::io::Error) -> AppError {
    AppError::new(
        ErrorCode::StorageUnavailable,
        "Access for AI apps could not be started.",
    )
    .with_action("Quit and reopen Meeting Desk, then try again.")
}

impl AiApps {
    /// `folder` is the app's alone, and is made when it is first needed.
    pub fn new(folder: PathBuf, desk: Arc<dyn Desk>) -> Self {
        Self(Arc::new(Inner {
            folder,
            desk,
            access: RwLock::default(),
            room: Mutex::default(),
            applying: Mutex::default(),
        }))
    }

    pub fn socket(&self) -> PathBuf {
        self.0.folder.join("socket")
    }

    /// Opens or closes. When this returns with reading off, every connection
    /// has ended and nothing an app asked for is still being done.
    pub fn apply(&self, access: AiAppsAccess) -> Result<()> {
        let _applying = lock(&self.0.applying);
        let access = access.checked();
        if !access.read {
            self.close();
        }
        let before = {
            let mut now = self
                .0
                .access
                .write()
                .unwrap_or_else(PoisonError::into_inner);
            std::mem::replace(&mut *now, access)
        };
        if access.read {
            if let Err(e) = self.open() {
                *self
                    .0
                    .access
                    .write()
                    .unwrap_or_else(PoisonError::into_inner) = AiAppsAccess::default();
                return Err(failed(e));
            }
            if before.change != access.change {
                self.tell_tools_changed();
            }
        }
        Ok(())
    }

    /// Oldest first.
    pub fn connected(&self) -> Vec<ConnectedAiApp> {
        let room = lock(&self.0.room);
        let apps = room.connections.iter().map(|c| ConnectedAiApp {
            id: c.id,
            name: c.name.clone(),
            since_ms: c.since_ms,
        });
        apps.collect()
    }

    fn close(&self) {
        let mut room = lock(&self.0.room);
        if room.door.take().is_some() {
            let _ = fs::remove_file(self.socket());
        }
        for connection in room.connections.drain(..) {
            let _ = connection.stream.shutdown(Shutdown::Both);
        }
    }

    fn open(&self) -> std::io::Result<()> {
        let mut room = lock(&self.0.room);
        if room.door.is_some() {
            return Ok(());
        }
        private_folder(&self.0.folder)?;
        let path = self.socket();
        // Left behind by a crash. Only one copy of the app runs at a time.
        match fs::remove_file(&path) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(e),
            _ => {}
        }
        let listener = UnixListener::bind(&path)?;
        fs::set_permissions(&path, Permissions::from_mode(0o600))?;
        listener.set_nonblocking(true)?;
        let (door, closed) = UnixStream::pair()?;
        let apps = self.clone();
        std::thread::Builder::new()
            .name("ai-apps".into())
            .spawn(move || apps.let_in(&listener, &closed))?;
        room.door = Some(door);
        Ok(())
    }

    fn let_in(&self, listener: &UnixListener, closed: &UnixStream) {
        while wait(listener, closed) {
            match listener.accept() {
                Ok((stream, _)) => {
                    if is_same_user(&stream) && self.welcome(stream).is_err() {
                        log::warn!("a connection of an AI app could not be opened");
                    }
                }
                // Went away again, or there are too many open files.
                Err(_) => std::thread::sleep(Duration::from_millis(50)),
            }
        }
    }

    /// Dropping the stream turns the app away.
    fn welcome(&self, stream: UnixStream) -> std::io::Result<()> {
        // On macOS it takes this over from the listener.
        stream.set_nonblocking(false)?;
        stream.set_write_timeout(Some(SEND_TIME))?;
        let (input, output) = (stream.try_clone()?, stream.try_clone()?);
        let (unsent, waiting) = sync_channel(MAX_UNSENT);
        let mut room = lock(&self.0.room);
        if room.door.is_none() || room.connections.len() >= MAX_CONNECTIONS {
            return Ok(());
        }
        room.entered += 1;
        let id = room.entered;
        room.connections.push(Connection {
            id,
            stream,
            unsent: unsent.clone(),
            name: None,
            since_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64),
            earlier: false,
            listeners: vec![],
        });
        drop(room);
        let place = Place {
            apps: self.clone(),
            id,
        };
        let sender = std::thread::Builder::new().spawn(move || send(output, &waiting));
        // On failure the place is dropped, which takes the connection back.
        sender?;
        std::thread::Builder::new().spawn(move || place.serve(input, &unsent))?;
        self.0.desk.connections_changed();
        Ok(())
    }

    fn tell_tools_changed(&self) {
        for connection in &lock(&self.0.room).connections {
            let listeners = connection.listeners.iter().map(Some);
            let unasked = connection.earlier.then_some(None);
            for listener in listeners.chain(unasked) {
                // One that is this far behind asks for the tools anyway.
                let _ = connection.unsent.try_send(protocol::list_changed(listener));
            }
        }
    }
}

/// A connection in the room. Dropping it takes the connection out.
struct Place {
    apps: AiApps,
    id: u32,
}

impl Drop for Place {
    fn drop(&mut self) {
        let inner = &self.apps.0;
        lock(&inner.room).connections.retain(|c| c.id != self.id);
        inner.desk.connections_changed();
    }
}

impl Place {
    fn serve(self, input: UnixStream, unsent: &SyncSender<Value>) {
        let mut input = BufReader::new(input);
        let mut line = vec![];
        loop {
            match read_line(&mut input, &mut line, MAX_REQUEST) {
                Ok(Line::Whole) => {}
                Ok(Line::TooLong) => {
                    // The helper never sends one, so this is something else.
                    let _ = unsent.send(protocol::too_long());
                    return;
                }
                Ok(Line::End) | Err(_) => return,
            }
            let answer = {
                let inner = &self.apps.0;
                let access = inner.access.read().unwrap_or_else(PoisonError::into_inner);
                if !access.read {
                    return;
                }
                protocol::answer(&line, *access, |tool, arguments| {
                    protocol::call(&*inner.desk, *access, tool, arguments)
                })
            };
            if let Some(news) = answer.news {
                self.note(news);
            }
            if let Some(message) = answer.message {
                if unsent.send(message).is_err() {
                    return;
                }
            }
        }
    }

    fn note(&self, news: News) {
        let mut room = lock(&self.apps.0.room);
        let Some(me) = room.connections.iter_mut().find(|c| c.id == self.id) else {
            return;
        };
        match news {
            News::Earlier => me.earlier = true,
            News::Listen(id) => {
                if me.listeners.len() < MAX_LISTENERS {
                    me.listeners.push(id);
                }
            }
            News::Cancelled(id) => me.listeners.retain(|l| *l != id),
            News::Name(name) => {
                me.name = Some(name);
                drop(room);
                self.apps.0.desk.connections_changed();
            }
        }
    }
}

fn send(mut output: UnixStream, waiting: &Receiver<Value>) {
    for message in waiting {
        let mut line = message.to_string();
        if line.len() > MAX_ANSWER {
            let text = "That is too much for one answer. Ask for less at a time.";
            line = protocol::error(message.get("id"), -32603, text).to_string();
        }
        line.push('\n');
        if output.write_all(line.as_bytes()).is_err() {
            break;
        }
    }
    // Also wakes the thread that reads.
    let _ = output.shutdown(Shutdown::Both);
}

/// Waits for an app. False once access has ended.
fn wait(listener: &UnixListener, closed: &UnixStream) -> bool {
    let watch = |fd| libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    let mut both = [watch(listener.as_raw_fd()), watch(closed.as_raw_fd())];
    // SAFETY: the array holds two valid entries for open descriptors.
    let found = unsafe { libc::poll(both.as_mut_ptr(), 2, -1) };
    // A signal interrupts it without a reason to stop.
    found < 0 || both[1].revents == 0
}

fn private_folder(folder: &Path) -> std::io::Result<()> {
    match DirBuilder::new().mode(0o700).create(folder) {
        // Not through a link that leads elsewhere.
        Err(e)
            if e.kind() == ErrorKind::AlreadyExists && fs::symlink_metadata(folder)?.is_dir() =>
        {
            fs::set_permissions(folder, Permissions::from_mode(0o700))
        }
        other => other,
    }
}
