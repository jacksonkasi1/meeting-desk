//! File-system calls that the standard library does not expose, and durable
//! writes built on them. All `unsafe` for the platform lives here.

use std::ffi::CString;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{Error, ErrorKind, Result, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::Path;

/// Creates one private directory. The parent must exist: creating parents
/// could write to the internal disk where an external volume was mounted.
pub(crate) fn private_dir(path: &Path) -> Result<()> {
    match DirBuilder::new().mode(0o700).create(path) {
        Err(e) if e.kind() == ErrorKind::AlreadyExists && path.is_dir() => {
            fs::set_permissions(path, fs::Permissions::from_mode(0o700))
        }
        other => other,
    }
}

/// Opens or creates a file only this user can read.
pub(crate) fn private_file(path: &Path) -> Result<File> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
}

/// Durably writes `dir/name`, which must not exist. A crash leaves nothing, a
/// `.part` file, or the complete file. `bytes` must already be encrypted.
pub(crate) fn write_new(dir: &Path, name: &str, bytes: &[u8]) -> Result<()> {
    let temp = dir.join(format!(".{name}.part"));
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&temp)?;
        file.write_all(bytes)?;
        flush(&file)?;
        rename_new(&temp, &dir.join(name))?;
        sync_dir(dir)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// Makes creations and removals inside a directory durable.
pub(crate) fn sync_dir(dir: &Path) -> Result<()> {
    flush(&File::open(dir)?)
}

/// `sync_all` is F_FULLFSYNC on macOS, which reaches the drive's own cache.
/// Some external file systems support only the weaker fsync.
fn flush(file: &File) -> Result<()> {
    use std::os::fd::AsRawFd;
    match file.sync_all() {
        Err(e) if unsupported(&e) => {
            // SAFETY: the descriptor is open for the duration of the call.
            check(unsafe { libc::fsync(file.as_raw_fd()) })
        }
        other => other,
    }
}

fn unsupported(e: &Error) -> bool {
    matches!(
        e.raw_os_error(),
        Some(libc::ENOTSUP | libc::EINVAL | libc::ENOTTY)
    )
}

/// Renames without ever replacing an existing file.
fn rename_new(from: &Path, to: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    {
        let (a, b) = (c_path(from)?, c_path(to)?);
        // SAFETY: both arguments are valid NUL-terminated strings.
        match check(unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) }) {
            Err(e) if unsupported(&e) => {}
            other => return other,
        }
    }
    if to.try_exists()? {
        return Err(ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

/// Asks Time Machine and Spotlight to skip a directory. Best effort: some
/// external file systems cannot store the attribute.
pub(crate) fn exclude_from_backup_and_search(dir: &Path) {
    let marked = private_file(&dir.join(".metadata_never_index"));
    if marked.is_err() || exclude_from_backup(dir).is_err() {
        log::warn!("could not exclude a data directory from backup or indexing");
    }
}

#[cfg(target_os = "macos")]
const BACKUP_ATTRIBUTE: &str = "com.apple.metadata:com_apple_backup_excludeItem";

/// The same attribute `tmutil addexclusion` writes.
#[cfg(target_os = "macos")]
fn exclude_from_backup(dir: &Path) -> Result<()> {
    let value = backup_plist();
    let (path, name) = (c_path(dir)?, CString::new(BACKUP_ATTRIBUTE)?);
    // SAFETY: the strings are NUL-terminated and `value` outlives the call.
    check(unsafe {
        libc::setxattr(
            path.as_ptr(),
            name.as_ptr(),
            value.as_ptr().cast(),
            value.len(),
            0,
            0,
        )
    })
}

#[cfg(not(target_os = "macos"))]
fn exclude_from_backup(_: &Path) -> Result<()> {
    Ok(())
}

/// A binary property list holding the single string "com.apple.backupd".
#[cfg(target_os = "macos")]
fn backup_plist() -> Vec<u8> {
    let text = b"com.apple.backupd";
    let mut out = b"bplist00\x5f\x10".to_vec();
    out.push(text.len() as u8);
    out.extend_from_slice(text);
    let table = out.len() as u64;
    out.push(8); // the string's offset
    out.extend_from_slice(&[0, 0, 0, 0, 0, 0, 1, 1]);
    out.extend_from_slice(&1u64.to_be_bytes());
    out.extend_from_slice(&0u64.to_be_bytes());
    out.extend_from_slice(&table.to_be_bytes());
    out
}

pub(crate) fn free_bytes(path: &Path) -> Result<u64> {
    disk_space(path).map(|(free, _)| free)
}

/// Free and total bytes of the disk that holds `path`.
pub(crate) fn disk_space(path: &Path) -> Result<(u64, u64)> {
    let path = c_path(path)?;
    // SAFETY: `statfs` is plain data and is filled in before it is read.
    unsafe {
        let mut stat: libc::statfs = std::mem::zeroed();
        check(libc::statfs(path.as_ptr(), &mut stat))?;
        let block = u64::from(stat.f_bsize);
        Ok((stat.f_bavail * block, stat.f_blocks * block))
    }
}

fn c_path(path: &Path) -> Result<CString> {
    Ok(CString::new(path.as_os_str().as_bytes())?)
}

fn check(status: libc::c_int) -> Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(Error::last_os_error())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_replaces_a_file() {
        let dir = tempfile::tempdir().unwrap();
        write_new(dir.path(), "a", b"one").unwrap();
        let again = write_new(dir.path(), "a", b"two").unwrap_err();
        assert_eq!(again.kind(), ErrorKind::AlreadyExists);
        assert_eq!(fs::read(dir.path().join("a")).unwrap(), b"one");
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn does_not_create_missing_parents() {
        let dir = tempfile::tempdir().unwrap();
        assert!(private_dir(&dir.path().join("gone/meeting")).is_err());
        assert!(!dir.path().join("gone").exists());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn backup_attribute_is_a_valid_property_list() {
        let dir = tempfile::tempdir().unwrap();
        exclude_from_backup_and_search(dir.path());
        let out = std::process::Command::new("/usr/bin/xattr")
            .args(["-px", BACKUP_ATTRIBUTE])
            .arg(dir.path())
            .output()
            .unwrap();
        let hex: String = String::from_utf8(out.stdout)
            .unwrap()
            .split_whitespace()
            .collect();
        let ours: String = backup_plist().iter().map(|b| format!("{b:02X}")).collect();
        assert_eq!(hex, ours);

        let file = dir.path().join("value.plist");
        fs::write(&file, backup_plist()).unwrap();
        let out = std::process::Command::new("/usr/bin/plutil")
            .arg("-p")
            .arg(file)
            .output()
            .unwrap();
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "\"com.apple.backupd\""
        );
    }
}
