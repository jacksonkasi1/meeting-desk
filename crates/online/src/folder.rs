//! An empty folder of its own for each program, so that it finds no file of
//! the person and leaves none behind.

use md_types::{AppError, ErrorCode, Result};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};

const PREFIX: &str = "meeting-desk-online-";

/// Removed with everything in it when dropped.
pub struct Folder(PathBuf);

impl Folder {
    pub fn new() -> Result<Self> {
        // The temporary folder of this user, which no backup includes.
        let name = format!("{PREFIX}{}-{}", std::process::id(), uuid::Uuid::new_v4());
        let path = std::env::temp_dir().join(name);
        let mut builder = std::fs::DirBuilder::new();
        builder.mode(0o700).create(&path).map_err(|_| no_folder())?;
        Ok(Self(path))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn write(&self, name: &str, content: &str) -> Result<()> {
        let path = self.0.join(name);
        let parent = path.parent().unwrap_or(&self.0);
        std::fs::create_dir_all(parent).map_err(|_| no_folder())?;
        std::fs::write(path, content).map_err(|_| no_folder())
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        // A program that is just ending may still add a file.
        for _ in 0..3 {
            if std::fs::remove_dir_all(&self.0).is_ok() || !self.0.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        log::warn!("a temporary folder could not be removed");
    }
}

fn no_folder() -> AppError {
    AppError::new(
        ErrorCode::StorageUnavailable,
        "The online model could not be started.",
    )
    .with_action("Check that the disk has free space.")
}

/// Removes what a crash left behind. Folders of a running copy stay.
pub fn clean_up() {
    let Ok(entries) = std::fs::read_dir(std::env::temp_dir()) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let owner = name
            .to_str()
            .and_then(|n| n.strip_prefix(PREFIX))
            .and_then(|n| n.split('-').next())
            .and_then(|pid| pid.parse::<i32>().ok());
        // SAFETY: signal 0 only asks whether the process exists.
        if owner.is_some_and(|pid| pid > 0 && unsafe { libc::kill(pid, 0) } != 0) {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}
