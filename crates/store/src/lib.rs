//! Encrypted storage: keys, the SQLCipher database and audio blocks.
//! See docs/architecture.md for the contract and docs/security.md for the
//! threat model.

mod assistant;
mod attachment;
mod audio;
mod block;
mod crypto;
mod db;
mod dictations;
mod edits;
mod error;
mod folders;
mod jobs;
#[cfg(target_os = "macos")]
mod keychain;
mod library;
mod live_words;
mod maintenance;
mod meaning;
mod meetings;
mod notes;
mod os;
mod parts;
mod people;
mod picture;
mod quick;
mod schema;
mod search;
mod secrets;
mod settings;
mod store;
mod summaries;
mod transcript;
mod trash;
mod versions;
mod voice_keys;

pub use assistant::{FinishedAnswer, FoundPassage};
pub use audio::{Addition, BlockInfo, NewPart, RecoveredAudio};
pub use jobs::JobUpdate;
#[cfg(target_os = "macos")]
pub use keychain::KeychainStore;
pub use library::LibraryEntry;
pub use maintenance::{Holdings, Sizes};
pub use meaning::{NearPiece, UnreadMeeting};
pub use meetings::{NewMeeting, NewTrack};
pub use notes::{
    NotePicture, PlacedPicture, SavedNoteFile, MAX_NOTE_FILE_BYTES, MAX_PICTURE_BYTES,
};
pub use parts::PartSpeaker;
pub use people::Person;
pub use secrets::{MemorySecretStore, SecretStore};
pub use store::Store;
pub use summaries::{SavedSummary, WaitingSummary};
pub use transcript::{NewSegment, NewSpeaker};
pub use trash::Moment;
