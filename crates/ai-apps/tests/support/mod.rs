//! A store in a temporary folder, and the real helper program as an AI app
//! starts it.

use md_ai_apps::{append_note, AiApps, Desk};
use md_store::*;
use md_types::*;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PATIENCE: Duration = Duration::from_secs(20);
pub const OFF: AiAppsAccess = AiAppsAccess {
    read: false,
    change: false,
};
pub const READ: AiAppsAccess = AiAppsAccess {
    read: true,
    change: false,
};
pub const CHANGE: AiAppsAccess = AiAppsAccess {
    read: true,
    change: true,
};

pub struct TestDesk {
    pub store: Store,
    pub live: Mutex<Option<LiveTranscript>>,
}

impl Desk for TestDesk {
    fn store(&self) -> &Store {
        &self.store
    }
    fn live(&self) -> Option<LiveTranscript> {
        self.live.lock().unwrap().clone()
    }
    fn create_folder(&self, name: &str) -> Result<Folder> {
        self.store.create_folder(name)
    }
    fn move_meeting(&self, id: &str, folder: Option<&str>) -> Result<()> {
        self.store.set_meeting_folder(id, folder).map(|_| ())
    }
    fn rename_meeting(&self, id: &str, title: &str) -> Result<()> {
        self.store.rename_meeting(id, title)
    }
    fn add_note(&self, id: &str, text: &str) -> Result<()> {
        append_note(&self.store, id, text)
    }
    fn trash_meeting(&self, id: &str) -> Result<()> {
        self.store.trash_meeting(id)
    }
    fn connections_changed(&self) {}
}

pub struct World {
    pub desk: Arc<TestDesk>,
    pub apps: AiApps,
    _folder: tempfile::TempDir,
}

impl World {
    pub fn new() -> Self {
        // The path of a socket has to be short.
        let folder = tempfile::tempdir_in("/tmp").unwrap();
        let secrets = Arc::new(MemorySecretStore::default());
        let store = Store::open(&folder.path().join("data"), secrets).unwrap();
        let desk = Arc::new(TestDesk {
            store,
            live: Mutex::default(),
        });
        let apps = AiApps::new(folder.path().join("ai-apps"), desk.clone());
        Self {
            desk,
            apps,
            _folder: folder,
        }
    }

    /// Two people take turns to say these.
    pub fn meeting(&self, title: &str, said: &[&str]) -> String {
        let new = NewMeeting {
            title: title.into(),
            origin: MeetingOrigin::Recorded,
            source_name: None,
            language: None,
            expected_speakers: None,
        };
        let track = NewTrack {
            label: "Microphone".into(),
            participant: None,
        };
        let store = &self.desk.store;
        let (meeting, _) = store
            .create_meeting(new, RecoveryPolicy::Recoverable, &[track])
            .unwrap();
        let speakers = ["Speaker 1", "Speaker 2"].map(|name| NewSpeaker { name: name.into() });
        let segments: Vec<_> = said
            .iter()
            .enumerate()
            .map(|(i, text)| NewSegment {
                track_index: 0,
                start_ms: i as i64 * 5000,
                end_ms: i as i64 * 5000 + 4000,
                speaker: Some(i % 2),
                text: (*text).into(),
                language: Some("en".into()),
                review: vec![],
            })
            .collect();
        store
            .replace_transcript(&meeting.id, &speakers, &segments, &UsedModels::default())
            .unwrap();
        store
            .set_meeting_status(&meeting.id, MeetingStatus::Ready)
            .unwrap();
        meeting.id
    }

    pub fn helper(&self) -> Helper {
        Helper::start(&self.apps.socket())
    }

    pub fn wait_for(&self, what: impl Fn(&[ConnectedAiApp]) -> bool) {
        let start = Instant::now();
        while !what(&self.apps.connected()) {
            assert!(start.elapsed() < PATIENCE, "the connections stay the same");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

/// The helper as an AI app uses it.
pub struct Helper {
    child: Child,
    input: Option<ChildStdin>,
    output: Receiver<Value>,
    asked: u32,
}

impl Helper {
    pub fn start(socket: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_meeting-desk-mcp"))
            .arg(socket)
            .env_clear()
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let out = BufReader::new(child.stdout.take().unwrap());
        let (sender, output) = channel();
        std::thread::spawn(move || {
            for line in out.lines().map_while(|l| l.ok()) {
                let _ = sender.send(serde_json::from_str(&line).expect("only messages"));
            }
        });
        Self {
            input: child.stdin.take(),
            child,
            output,
            asked: 0,
        }
    }

    pub fn write(&mut self, text: &str) {
        let input = self.input.as_mut().unwrap();
        input.write_all(text.as_bytes()).unwrap();
        input.write_all(b"\n").unwrap();
    }

    pub fn read(&self) -> Value {
        self.output.recv_timeout(PATIENCE).expect("an answer")
    }

    pub fn ask(&mut self, method: &str, params: Value) -> Value {
        self.asked += 1;
        let id = self.asked;
        let message = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params });
        self.write(&message.to_string());
        let answer = self.read();
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    pub fn open(&mut self, name: &str) -> Value {
        let params = json!({
            "protocolVersion": "2025-11-25",
            "capabilities": {},
            "clientInfo": { "name": name, "version": "1" },
        });
        let opened = self.ask("initialize", params);
        self.write(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
        opened
    }

    /// What a tool says: its text, and whether it failed.
    fn call(&mut self, tool: &str, arguments: Value) -> (String, bool) {
        let mut answer = self.ask(
            "tools/call",
            json!({ "name": tool, "arguments": arguments }),
        );
        let result = answer["result"].take();
        let text = result["content"][0]["text"].as_str();
        (
            text.unwrap_or_else(|| panic!("{tool}: {answer}"))
                .to_owned(),
            result["isError"] == true,
        )
    }

    pub fn get(&mut self, tool: &str, arguments: Value) -> Value {
        let (text, failed) = self.call(tool, arguments);
        assert!(!failed, "{tool}: {text}");
        serde_json::from_str(&text).unwrap_or(Value::String(text))
    }

    pub fn refused(&mut self, tool: &str, arguments: Value) -> String {
        let (text, failed) = self.call(tool, arguments);
        assert!(failed, "{tool} worked: {text}");
        text
    }

    pub fn tools(&mut self) -> Vec<String> {
        let list = self.ask("tools/list", json!({}));
        let tools = list["result"]["tools"].as_array().unwrap().iter();
        tools
            .map(|t| t["name"].as_str().unwrap().to_owned())
            .collect()
    }

    /// Ends as an AI app ends it, and returns what was still said.
    pub fn end(mut self) -> Vec<Value> {
        drop(self.input.take());
        assert!(self.child.wait().unwrap().success());
        self.output.iter().collect()
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
