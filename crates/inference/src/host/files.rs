//! Where installed models live and how their integrity is tracked.
//!
//! `<root>/<model id>/` holds the files and a receipt. The folder appears in
//! one rename, after every checksum matched. `<root>/.partial/` holds
//! unfinished work.

use crate::catalogue::{self, Entry};
use md_types::{AppError, CancelToken, ErrorCode, ModelFile, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

const RECEIPT: &str = "installed.json";
const PARTIAL: &str = ".partial";
pub const IMPORTED_PREFIX: &str = "imported-";

#[derive(Debug, Serialize, Deserialize)]
struct Receipt {
    /// Size and modification time of each file when its checksum matched.
    files: BTreeMap<String, (u64, i64)>,
    /// Set for models that are not in the catalogue.
    imported: Option<Entry>,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub enum OnDisk {
    Missing,
    Installed,
    /// Present, but not as it was when it was verified.
    Changed,
}

#[derive(Clone)]
pub struct Files {
    root: PathBuf,
}

impl Files {
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root).map_err(storage)?;
        // Unlike a download, an import that was interrupted is not continued.
        for item in fs::read_dir(root.join(PARTIAL))
            .into_iter()
            .flatten()
            .flatten()
        {
            if item.path().extension().is_some_and(|e| e == "import") {
                let _ = fs::remove_dir_all(item.path());
            }
        }
        Ok(Self {
            root: root.canonicalize().map_err(storage)?,
        })
    }

    pub fn dir(&self, id: &str) -> PathBuf {
        self.root.join(id)
    }

    pub fn partial(&self, id: &str) -> PathBuf {
        self.root.join(PARTIAL).join(id)
    }

    fn receipt(&self, id: &str) -> Option<Receipt> {
        let data = fs::read(self.dir(id).join(RECEIPT)).ok()?;
        serde_json::from_slice(&data).ok()
    }

    /// Cheap enough to call on every refresh: compares sizes and times.
    pub fn state(&self, entry: &Entry) -> OnDisk {
        let id = &entry.descriptor.id;
        let Some(receipt) = self.receipt(id) else {
            return OnDisk::Missing;
        };
        let same = entry.descriptor.files.iter().all(|file| {
            let now = stamp(&self.dir(id).join(&file.name)).ok();
            now.is_some_and(|s| s.0 == file.bytes) && now.as_ref() == receipt.files.get(&file.name)
        });
        if same {
            OnDisk::Installed
        } else {
            OnDisk::Changed
        }
    }

    /// Reads every byte. Refreshes the receipt when all checksums match.
    pub fn verify(&self, entry: &Entry, cancel: &CancelToken) -> Result<()> {
        let id = &entry.descriptor.id;
        let mut receipt = self.receipt(id).ok_or_else(|| missing(entry))?;
        for file in &entry.descriptor.files {
            let path = self.dir(id).join(&file.name);
            matches(&path, file, cancel)?;
            receipt
                .files
                .insert(file.name.clone(), stamp(&path).map_err(storage)?);
        }
        write_receipt(&self.dir(id), &receipt)
    }

    /// Moves a prepared folder into place. The caller has verified the files.
    pub fn install(&self, entry: &Entry, staged: &Path, imported: bool) -> Result<()> {
        let mut files = BTreeMap::new();
        for file in &entry.descriptor.files {
            let path = staged.join(&file.name);
            File::open(&path)
                .and_then(|f| f.sync_all())
                .map_err(storage)?;
            files.insert(file.name.clone(), stamp(&path).map_err(storage)?);
        }
        let imported = imported.then(|| entry.clone());
        write_receipt(staged, &Receipt { files, imported })?;
        let target = self.dir(&entry.descriptor.id);
        if target.exists() {
            fs::remove_dir_all(&target).map_err(storage)?;
        }
        fs::rename(staged, &target).map_err(storage)
    }

    pub fn remove(&self, id: &str) -> Result<()> {
        for path in [self.dir(id), self.partial(id)] {
            match fs::remove_dir_all(path) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(storage(e)),
                _ => {}
            }
        }
        Ok(())
    }

    /// Models the user brought that are not in the catalogue.
    pub fn imported(&self) -> Vec<Entry> {
        let Ok(folder) = fs::read_dir(&self.root) else {
            return vec![];
        };
        let mut found: Vec<Entry> = folder
            .flatten()
            .filter_map(|item| {
                let id = item.file_name().into_string().ok()?;
                let entry = self.receipt(&id)?.imported?;
                let honest = id.starts_with(IMPORTED_PREFIX) && entry.descriptor.id == id;
                (honest && catalogue::check(&entry).is_ok()).then_some(entry)
            })
            .collect();
        found.sort_by(|a, b| a.descriptor.id.cmp(&b.descriptor.id));
        found
    }

    pub fn disk_bytes(&self) -> u64 {
        size(&self.root)
    }

    /// One model with its unfinished download.
    pub fn model_bytes(&self, id: &str) -> u64 {
        size(&self.dir(id)) + size(&self.partial(id))
    }

    pub fn ensure_space(&self, needed: u64) -> Result<()> {
        const MARGIN: u64 = 512 * 1024 * 1024;
        let free = free_bytes(&self.root).unwrap_or(u64::MAX);
        if free >= needed.saturating_add(MARGIN) {
            return Ok(());
        }
        let gb = |bytes: u64| bytes as f64 / 1e9;
        Err(AppError::new(
            ErrorCode::DiskFull,
            format!(
                "The model needs {:.1} GB of disk space; {:.1} GB is free",
                gb(needed),
                gb(free)
            ),
        )
        .with_action("Free some disk space and try again"))
    }
}

fn size(dir: &Path) -> u64 {
    let Ok(items) = fs::read_dir(dir) else {
        return 0;
    };
    items
        .flatten()
        .map(|item| match item.metadata() {
            Ok(m) if m.is_dir() => size(&item.path()),
            Ok(m) => m.len(),
            Err(_) => 0,
        })
        .sum()
}

fn write_receipt(dir: &Path, receipt: &Receipt) -> Result<()> {
    let data =
        serde_json::to_vec(receipt).map_err(|_| AppError::internal("Receipt not written"))?;
    let temporary = dir.join(".installed.tmp");
    fs::write(&temporary, data).map_err(storage)?;
    fs::rename(temporary, dir.join(RECEIPT)).map_err(storage)
}

fn stamp(path: &Path) -> io::Result<(u64, i64)> {
    let m = fs::metadata(path)?;
    Ok((
        m.len(),
        m.mtime()
            .wrapping_mul(1_000_000_000)
            .wrapping_add(m.mtime_nsec()),
    ))
}

fn free_bytes(path: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: a NUL-terminated path and a zeroed struct for the result.
    unsafe {
        let mut info: libc::statfs = std::mem::zeroed();
        (libc::statfs(path.as_ptr(), &mut info) == 0)
            .then(|| info.f_bavail.saturating_mul(info.f_bsize.into()))
    }
}

pub fn sha256(path: &Path, cancel: &CancelToken) -> Result<String> {
    let mut file = File::open(path).map_err(storage)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0u8; 1 << 20];
    loop {
        cancel.check()?;
        match file.read(&mut buffer).map_err(storage)? {
            0 => break,
            n => hash.update(&buffer[..n]),
        }
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

pub fn matches(path: &Path, file: &ModelFile, cancel: &CancelToken) -> Result<()> {
    let right_size = fs::metadata(path).is_ok_and(|m| m.len() == file.bytes);
    if right_size && sha256(path, cancel)? == file.sha256 {
        Ok(())
    } else {
        Err(corrupted())
    }
}

pub fn corrupted() -> AppError {
    AppError::new(
        ErrorCode::ModelCorrupted,
        "The model file is damaged or not the expected one",
    )
    .with_action("Remove the model and install it again")
}

pub fn missing(entry: &Entry) -> AppError {
    AppError::new(
        ErrorCode::ModelMissing,
        format!("{} is not installed", entry.descriptor.name),
    )
    .with_action("Download or import it in Settings, Models")
}

/// Never includes the path: errors reach the screen and the log.
pub fn storage(error: io::Error) -> AppError {
    if error.kind() == io::ErrorKind::StorageFull {
        return AppError::new(ErrorCode::DiskFull, "The disk is full")
            .with_action("Free some disk space and try again");
    }
    AppError::new(
        ErrorCode::StorageUnavailable,
        "A model file could not be read or written",
    )
    .with_action("Check that the disk is connected and that you may use this folder")
}
