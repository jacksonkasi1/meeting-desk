//! Maps low-level failures to user-facing errors. Messages never carry paths,
//! SQL or stored content.

use md_types::{AppError, ErrorCode};
use rusqlite::ffi;

/// Lets code inside a transaction use `?` on both database and domain errors.
#[derive(Debug)]
pub(crate) enum StoreError {
    Db(rusqlite::Error),
    App(AppError),
}

pub(crate) type R<T> = Result<T, StoreError>;

impl From<rusqlite::Error> for StoreError {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}

impl From<AppError> for StoreError {
    fn from(e: AppError) -> Self {
        Self::App(e)
    }
}

impl From<StoreError> for AppError {
    fn from(e: StoreError) -> Self {
        match e {
            StoreError::App(e) => e,
            StoreError::Db(e) => database(&e),
        }
    }
}

fn database(e: &rusqlite::Error) -> AppError {
    if matches!(e, rusqlite::Error::QueryReturnedNoRows) {
        return not_found();
    }
    let Some(code) = e.sqlite_error().map(|e| i32::from(e.extended_code)) else {
        return AppError::internal("The database returned unexpected data.");
    };
    match code & 0xff {
        ffi::SQLITE_FULL => disk_full(),
        ffi::SQLITE_CANTOPEN | ffi::SQLITE_IOERR | ffi::SQLITE_READONLY => AppError::new(
            ErrorCode::StorageUnavailable,
            "The database could not be read or saved.",
        )
        .with_action("Check that the disk is available and has free space, then try again."),
        ffi::SQLITE_NOTADB => wrong_key(),
        _ => AppError::internal(format!("The database reported error {code}.")),
    }
}

pub(crate) fn io(e: &std::io::Error) -> AppError {
    match e.raw_os_error() {
        Some(libc::ENOSPC | libc::EDQUOT) => disk_full(),
        _ => storage_unavailable(),
    }
}

pub(crate) fn disk_full() -> AppError {
    AppError::new(ErrorCode::DiskFull, "The disk is full.")
        .with_action("Free some space or choose another storage folder.")
}

pub(crate) fn storage_unavailable() -> AppError {
    AppError::new(
        ErrorCode::StorageUnavailable,
        "The audio storage folder is not available.",
    )
    .with_action("Reconnect the drive or choose another storage folder.")
}

pub(crate) fn wrong_key() -> AppError {
    AppError::new(
        ErrorCode::Encryption,
        "The database could not be unlocked with the key in the Keychain.",
    )
}

pub(crate) fn not_found() -> AppError {
    AppError::new(ErrorCode::NotFound, "That item no longer exists.")
}

pub(crate) fn invalid(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, message)
}

pub(crate) fn state(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidState, message)
}

/// Somebody was quicker, and newer work is never overwritten.
pub(crate) fn changed_since() -> AppError {
    state("This has been changed in the meantime, so it was left as it is.")
}

pub(crate) fn corrupted(message: &str) -> AppError {
    AppError::new(ErrorCode::AudioCorrupted, message)
}

pub(crate) fn disposed() -> AppError {
    AppError::new(
        ErrorCode::AudioDisposed,
        "This meeting's audio has been deleted.",
    )
}

pub(crate) fn key_lost() -> AppError {
    AppError::new(
        ErrorCode::Encryption,
        "The key for this audio was kept only in memory and is gone. The audio cannot be recovered.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_disk_and_lost_volume_have_their_own_codes() {
        let code = |n| io(&std::io::Error::from_raw_os_error(n)).code;
        assert_eq!(code(libc::ENOSPC), ErrorCode::DiskFull);
        assert_eq!(code(libc::EDQUOT), ErrorCode::DiskFull);
        for n in [libc::ENOENT, libc::EIO, libc::ENXIO, libc::EROFS] {
            assert_eq!(code(n), ErrorCode::StorageUnavailable);
        }
        let full = rusqlite::Error::SqliteFailure(ffi::Error::new(ffi::SQLITE_FULL), None);
        assert_eq!(
            AppError::from(StoreError::from(full)).code,
            ErrorCode::DiskFull
        );
    }
}
