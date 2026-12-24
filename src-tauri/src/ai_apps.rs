//! What AI apps on this Mac may do with the running app. The rules, the socket
//! and the protocol are in `md-ai-apps`.

use crate::float::windows::Windows;
use crate::{commands, state::App};
use md_ai_apps::{append_note, Desk};
use md_engine::Engine;
use md_store::Store;
use md_types::*;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use tauri::{AppHandle, Emitter, Manager};

/// The program an AI app starts. It stands beside the app's own executable.
const HELPER: &str = "meeting-desk-mcp";
/// The name under which AI apps list this app.
const SERVER: &str = "meeting-desk";
/// Holds notes as a window would while something is added to them.
const WRITER: &str = "ai-apps";

struct AppDesk {
    app: AppHandle,
    engine: Engine,
    /// Two notes at once would lose one of them.
    adding: Mutex<()>,
}

pub fn desk(app: &AppHandle, engine: &Engine) -> Arc<dyn Desk> {
    Arc::new(AppDesk {
        app: app.clone(),
        engine: engine.clone(),
        adding: Mutex::default(),
    })
}

/// Opens the socket if a person allowed it before.
pub fn start(app: &AppHandle) {
    let state = app.state::<App>();
    let settings = state.engine.store.settings();
    let started = settings.and_then(|s| state.ai_apps.apply(s.ai_apps));
    if let Err(e) = started {
        log::warn!("access for AI apps could not be started");
        state.add_early_notice(e);
    }
}

impl AppDesk {
    fn tell(&self, event: &str) {
        let _ = self.app.emit(event, ());
    }
}

impl Desk for AppDesk {
    fn store(&self) -> &Store {
        &self.engine.store
    }

    fn live(&self) -> Option<LiveTranscript> {
        let recording = self.engine.recording_status()?;
        self.engine.live_transcript(&recording.meeting_id)
    }

    fn create_folder(&self, name: &str) -> Result<Folder> {
        let folder = self.engine.store.create_folder(name)?;
        self.tell("meetings-changed");
        Ok(folder)
    }

    fn move_meeting(&self, id: &str, folder: Option<&str>) -> Result<()> {
        self.engine.store.set_meeting_folder(id, folder)?;
        self.tell("meetings-changed");
        Ok(())
    }

    fn rename_meeting(&self, id: &str, title: &str) -> Result<()> {
        commands::rename_meeting(&self.app, id, title)
    }

    /// A window that has these notes open saves them first and shows the new
    /// ones after.
    fn add_note(&self, id: &str, text: &str) -> Result<()> {
        let _adding = self.adding.lock().unwrap_or_else(PoisonError::into_inner);
        let windows = self.app.state::<Windows>();
        windows.claim(&self.app, id, WRITER);
        let added = append_note(&self.engine.store, id, text);
        windows.release(id, WRITER);
        let _ = self.app.emit("notes-released", id);
        added?;
        self.tell("notes-changed");
        Ok(())
    }

    fn trash_meeting(&self, id: &str) -> Result<()> {
        self.engine.trash_meeting(id)
    }

    fn connections_changed(&self) {
        self.tell("ai-apps-changed");
    }
}

pub fn info(state: &App) -> Result<AiAppsInfo> {
    let helper = std::env::current_exe()
        .ok()
        .map(|exe| exe.with_file_name(HELPER))
        .filter(|helper| helper.is_file())
        .ok_or_else(|| {
            AppError::new(
                ErrorCode::NotFound,
                "The part of Meeting Desk that AI apps need is missing.",
            )
            .with_action("Install Meeting Desk again.")
        })?;
    let socket = state.ai_apps.socket();
    Ok(AiAppsInfo {
        configuration: configuration(&helper, &socket),
        command: command(&helper, &socket),
        connected: state.ai_apps.connected(),
    })
}

fn configuration(helper: &Path, socket: &Path) -> String {
    let servers = serde_json::json!({
        "mcpServers": { SERVER: {
            "command": helper.to_string_lossy(),
            "args": [socket.to_string_lossy()],
        } },
    });
    format!("{servers:#}")
}

fn command(helper: &Path, socket: &Path) -> String {
    let [helper, socket] = [helper, socket].map(|path| {
        let path = path.to_string_lossy();
        format!("'{}'", path.replace('\'', r"'\''"))
    });
    format!("claude mcp add --scope user {SERVER} -- {helper} {socket}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_copied_works_with_spaces_and_quotes() {
        let helper = Path::new("/Applications/Meeting Desk.app/Contents/MacOS/meeting-desk-mcp");
        let socket = Path::new("/Users/o'neil/Library/ai-apps/socket");
        assert_eq!(
            command(helper, socket),
            "claude mcp add --scope user meeting-desk -- \
             '/Applications/Meeting Desk.app/Contents/MacOS/meeting-desk-mcp' \
             '/Users/o'\\''neil/Library/ai-apps/socket'"
        );
        let text = configuration(helper, socket);
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        let server = &json["mcpServers"]["meeting-desk"];
        assert_eq!(server["command"], helper.to_str().unwrap());
        assert_eq!(server["args"][0], socket.to_str().unwrap());
    }
}
