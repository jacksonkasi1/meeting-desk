//! Encrypted storage: keys, the SQLCipher database and audio blocks.
//! See docs/architecture.md for the contract and docs/security.md for the
//! threat model.

mod audio;
mod block;
mod crypto;
mod db;
mod edits;
mod error;
mod folders;
mod jobs;
#[cfg(target_os = "macos")]
mod keychain;
mod maintenance;
mod meetings;
mod os;
mod schema;
mod search;
mod secrets;
mod settings;
mod store;
mod transcript;
mod versions;

pub use audio::{BlockInfo, RecoveredAudio};
pub use jobs::JobUpdate;
#[cfg(target_os = "macos")]
pub use keychain::KeychainStore;
pub use maintenance::Sizes;
pub use meetings::{NewMeeting, NewTrack};
pub use secrets::{MemorySecretStore, SecretStore};
pub use store::Store;
pub use transcript::{NewSegment, NewSpeaker};
