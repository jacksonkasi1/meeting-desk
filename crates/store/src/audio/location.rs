//! Where audio lives. The user picks a folder; the app keeps its files in a
//! subfolder it owns. Missing folders are reported, never recreated or
//! replaced by another location: a missing folder usually means that an
//! external drive is not connected.

use crate::error::{self, invalid, storage_unavailable};
use crate::store::lock;
use crate::{os, settings, Store};
use md_types::Result;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

const MANAGED_DIR: &str = "Meeting Desk Audio";

pub(crate) fn default_root(data_dir: &Path) -> PathBuf {
    data_dir.join("audio")
}

fn managed(chosen: &Path) -> PathBuf {
    if chosen.file_name().is_some_and(|n| n == MANAGED_DIR) {
        chosen.to_path_buf()
    } else {
        chosen.join(MANAGED_DIR)
    }
}

impl Store {
    /// The folder that receives new meetings' audio. It may be unavailable.
    pub fn audio_dir(&self) -> PathBuf {
        self.audio_root(self.custom_root().as_deref())
    }

    pub fn storage_available(&self) -> bool {
        self.audio_dir().is_dir()
    }

    /// Stores new meetings' audio in a subfolder of `dir`, or in the data
    /// folder for None, and saves `Settings.storage_path`. Existing meetings
    /// stay where they are.
    pub fn set_audio_dir(&self, dir: Option<&Path>) -> Result<()> {
        let storage_path = match dir {
            None => None,
            Some(dir) => {
                let text = dir.to_str().filter(|_| dir.is_absolute());
                let text = text
                    .ok_or_else(|| invalid("That folder cannot be used."))?
                    .to_owned();
                prepare(&managed(dir)).map_err(|e| error::io(&e))?;
                Some(text)
            }
        };
        self.0.write(|tx| {
            let current = settings::load(tx)?;
            settings::save(
                tx,
                &md_types::Settings {
                    storage_path: storage_path.clone(),
                    ..current
                },
            )
        })?;
        *lock(&self.0.storage_path) = storage_path;
        self.remove_pending_files()
    }

    /// The managed folder outside the data directory, if one was chosen.
    pub(crate) fn custom_root(&self) -> Option<String> {
        let chosen = lock(&self.0.storage_path).clone()?;
        // Joining an ASCII name to UTF-8 text stays UTF-8.
        managed(Path::new(&chosen)).to_str().map(str::to_owned)
    }

    pub(crate) fn audio_root(&self, custom: Option<&str>) -> PathBuf {
        custom.map_or_else(|| default_root(&self.0.data_dir), PathBuf::from)
    }

    /// Removes a meeting's folder and checks that it is gone.
    pub(crate) fn remove_audio_files(&self, root: Option<&str>, meeting_id: &str) -> Result<()> {
        super::meeting_uuid(meeting_id)?;
        let root = self.audio_root(root);
        if !root.is_dir() {
            return Err(storage_unavailable());
        }
        let dir = root.join(meeting_id);
        match std::fs::remove_dir_all(&dir) {
            Err(e) if e.kind() != ErrorKind::NotFound => return Err(error::io(&e)),
            _ => {}
        }
        os::sync_dir(&root).map_err(|e| error::io(&e))?;
        match dir.try_exists() {
            Ok(false) => Ok(()),
            _ => Err(storage_unavailable()),
        }
    }

    /// Finishes deletions that were waiting for a drive.
    pub(crate) fn remove_pending_files(&self) -> Result<()> {
        let pending: Vec<(String, Option<String>)> = self.0.read(|db| {
            let mut statement =
                db.prepare("SELECT meeting_id, audio_root FROM pending_removals")?;
            let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        })?;
        for (id, root) in pending {
            if self.remove_audio_files(root.as_deref(), &id).is_ok() {
                self.0.write(|tx| {
                    tx.execute("DELETE FROM pending_removals WHERE meeting_id = ?1", [&id])?;
                    Ok(())
                })?;
            }
        }
        Ok(())
    }
}

/// Creates the managed folder and proves that it accepts files.
fn prepare(dir: &Path) -> std::io::Result<()> {
    os::private_dir(dir)?;
    os::exclude_from_backup_and_search(dir);
    let probe = format!(".probe-{}", uuid::Uuid::new_v4());
    os::write_new(dir, &probe, b"probe")?;
    std::fs::remove_file(dir.join(probe))
}
