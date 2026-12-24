//! Lets AI apps on this Mac read meetings, and change a few things about them,
//! over the Model Context Protocol. An app starts the helper program
//! `meeting-desk-mcp`, which connects to a socket of this crate's [`AiApps`].
//! See docs/ai-apps.md.

mod export;
mod lines;
mod notes;
mod protocol;
mod server;
mod time;
mod tools;

pub use notes::append as append_note;
pub use server::AiApps;

use md_store::Store;
use md_types::{Folder, LiveTranscript, Result};

/// The running app, as far as AI apps may use it. There is deliberately
/// nothing here for sound, recording, settings or deleting for good.
pub trait Desk: Send + Sync {
    fn store(&self) -> &Store;
    /// What is being said. None unless a recording is running.
    fn live(&self) -> Option<LiveTranscript>;
    fn create_folder(&self, name: &str) -> Result<Folder>;
    /// Out of any folder with None.
    fn move_meeting(&self, id: &str, folder: Option<&str>) -> Result<()>;
    fn rename_meeting(&self, id: &str, title: &str) -> Result<()>;
    /// At the end of the notes; see [`append_note`].
    fn add_note(&self, id: &str, text: &str) -> Result<()>;
    fn trash_meeting(&self, id: &str) -> Result<()>;
    /// An app has connected, said its name or gone.
    fn connections_changed(&self);
}
