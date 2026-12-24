//! The program an AI app starts to reach Meeting Desk. It passes messages
//! between its own input and output and the socket of the running app, and
//! knows nothing about meetings. Without the app it answers by itself, so that
//! a person learns what to do.
//!
//! Its one argument is the path of the socket.

#[path = "../lines.rs"]
mod lines;

use lines::{read_line, Line, HELLO, MAX_ANSWER, MAX_REQUEST};
use serde_json::{json, Map, Value};
use std::io::{BufReader, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// Requests that may wait for an answer at one time.
const MAX_WAITING: usize = 64;
const UNREACHABLE: &str = "Meeting Desk cannot be reached. Ask the user to open Meeting Desk and \
    to check in its settings that AI apps may read meetings. Then try again.";

/// A request without an answer yet.
struct Waiting {
    id: Value,
    /// Its failure is a result, which a model gets to read.
    is_call: bool,
    connection: u64,
}

#[derive(Default)]
struct State {
    /// With its number, because the app may be closed and opened again.
    connection: Option<(u64, UnixStream)>,
    opened: u64,
    waiting: Vec<Waiting>,
    /// What the AI app calls itself.
    name: Option<String>,
}

struct Relay {
    socket: PathBuf,
    state: Arc<Mutex<State>>,
    reader: Option<JoinHandle<()>>,
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn main() {
    let mut arguments = std::env::args_os().skip(1);
    let (Some(socket), None) = (arguments.next(), arguments.next()) else {
        eprintln!("Copy the configuration for AI apps from the settings of Meeting Desk.");
        std::process::exit(64);
    };
    let mut relay = Relay {
        socket: socket.into(),
        state: Arc::default(),
        reader: None,
    };
    let mut input = BufReader::new(std::io::stdin().lock());
    let mut line = vec![];
    loop {
        match read_line(&mut input, &mut line, MAX_REQUEST) {
            Ok(Line::Whole) => relay.take(&line),
            Ok(Line::TooLong) => print(&error(None, -32600, "This message is too long.")),
            Ok(Line::End) | Err(_) => break,
        }
    }
    relay.finish();
}

impl Relay {
    fn take(&mut self, line: &[u8]) {
        if line.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let message = match serde_json::from_slice(line) {
            Ok(Value::Object(message)) => message,
            Ok(_) => return print(&error(None, -32600, "Send one message at a time.")),
            Err(_) => return print(&error(None, -32700, "This message is not valid JSON.")),
        };
        let news = self.note_name(&message);
        let id = message.get("id").filter(|id| !id.is_null());
        let request = id.zip(message.get("method")).map(|(id, method)| Waiting {
            id: id.clone(),
            is_call: method == "tools/call",
            connection: 0,
        });
        match request {
            Some(request) => self.ask(line, request, news),
            // Without a connection there is nobody it could matter to.
            None => {
                let open = lock(&self.state)
                    .connection
                    .as_ref()
                    .map(|c| c.1.try_clone());
                if let Some(Ok(mut stream)) = open {
                    let _ = send(&mut stream, line);
                }
            }
        }
    }

    /// Returns whether the app has to be told a new name.
    fn note_name(&self, message: &Map<String, Value>) -> bool {
        let Some(params) = message.get("params") else {
            return false;
        };
        let modern = &params["_meta"]["io.modelcontextprotocol/clientInfo"];
        let info = if modern.is_object() {
            modern
        } else if message.get("method").is_some_and(|m| m == "initialize") {
            &params["clientInfo"]
        } else {
            return false;
        };
        let said = info["title"].as_str().or(info["name"].as_str());
        let mut state = lock(&self.state);
        if said.is_none() || state.name.as_deref() == said {
            return false;
        }
        state.name = said.map(str::to_owned);
        true
    }

    fn ask(&mut self, line: &[u8], mut request: Waiting, mut news: bool) {
        if lock(&self.state).waiting.len() >= MAX_WAITING {
            return print(&failure(&request, "Too many requests at once. Try again."));
        }
        // A second time, because the app may have been opened again since.
        for _ in 0..2 {
            let Some((number, mut stream, is_new)) = self.connection() else {
                break;
            };
            let id = request.id.clone();
            {
                let mut state = lock(&self.state);
                if state.connection.as_ref().is_none_or(|c| c.0 != number) {
                    continue;
                }
                request.connection = number;
                state.waiting.push(request);
            }
            let hello = lock(&self.state).name.clone().filter(|_| news || is_new);
            let hello = hello.map(
                |name| json!({ "jsonrpc": "2.0", "method": HELLO, "params": { "name": name } }),
            );
            let sent = hello
                .map_or(Ok(()), |h| send(&mut stream, h.to_string().as_bytes()))
                .and_then(|()| send(&mut stream, line));
            if sent.is_ok() {
                return;
            }
            // It never arrived. The other thread may have said so already.
            let mut state = lock(&self.state);
            let place = state.waiting.iter().position(|w| w.id == id);
            let Some(place) = place else { return };
            request = state.waiting.swap_remove(place);
            state.connection.take_if(|c| c.0 == number);
            news = true;
        }
        print(&failure(&request, UNREACHABLE));
    }

    /// The open connection or a new one, and whether it is new.
    fn connection(&mut self) -> Option<(u64, UnixStream, bool)> {
        let mut state = lock(&self.state);
        if let Some((number, stream)) = &state.connection {
            return Some((*number, stream.try_clone().ok()?, false));
        }
        let stream = UnixStream::connect(&self.socket).ok()?;
        if !lines::is_same_user(&stream) {
            return None;
        }
        state.opened += 1;
        let number = state.opened;
        let (answers, copy) = (stream.try_clone().ok()?, stream.try_clone().ok()?);
        state.connection = Some((number, stream));
        drop(state);
        let state = self.state.clone();
        self.reader = Some(std::thread::spawn(move || pass_on(&state, number, answers)));
        Some((number, copy, true))
    }

    /// The AI app sends nothing more. What it asked is still answered.
    fn finish(mut self) {
        if let Some((_, stream)) = &lock(&self.state).connection {
            let _ = stream.shutdown(Shutdown::Write);
        }
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

/// Prints what the app sends until the connection ends.
fn pass_on(state: &Mutex<State>, number: u64, answers: UnixStream) {
    let mut answers = BufReader::new(answers);
    let mut line = vec![];
    while let Ok(Line::Whole) = read_line(&mut answers, &mut line, MAX_ANSWER) {
        let Ok(message) = serde_json::from_slice::<Value>(&line) else {
            break;
        };
        if message.get("method").is_none() {
            if let Some(id) = message.get("id") {
                lock(state).waiting.retain(|w| w.id != *id);
            }
        }
        print(&message);
    }
    let left: Vec<Waiting> = {
        let mut state = lock(state);
        state.connection.take_if(|c| c.0 == number);
        let waiting = std::mem::take(&mut state.waiting);
        let (left, others) = waiting.into_iter().partition(|w| w.connection == number);
        state.waiting = others;
        left
    };
    for request in &left {
        print(&failure(request, UNREACHABLE));
    }
}

fn send(stream: &mut UnixStream, line: &[u8]) -> std::io::Result<()> {
    stream.write_all(line)?;
    stream.write_all(b"\n")
}

fn failure(request: &Waiting, text: &str) -> Value {
    if !request.is_call {
        return error(Some(&request.id), -32603, text);
    }
    json!({ "jsonrpc": "2.0", "id": request.id, "result": {
        "resultType": "complete",
        "content": [{ "type": "text", "text": text }],
        "isError": true,
    } })
}

fn error(id: Option<&Value>, code: i32, text: &str) -> Value {
    let mut message = json!({ "jsonrpc": "2.0", "error": { "code": code, "message": text } });
    if let Some(id) = id {
        message["id"] = id.clone();
    }
    message
}

/// Values print without line breaks, as the protocol wants. Nobody is left to
/// talk to when it fails.
fn print(message: &Value) {
    let mut out = std::io::stdout().lock();
    if writeln!(out, "{message}")
        .and_then(|()| out.flush())
        .is_err()
    {
        std::process::exit(0);
    }
}
