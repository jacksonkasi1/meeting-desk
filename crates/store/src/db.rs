use crate::crypto::{failed, Key};
use crate::error::{wrong_key, R};
use rusqlite::types::Type;
use rusqlite::{ffi, Connection, OpenFlags, Row};
use serde::de::DeserializeOwned;
use serde::Serialize;
use std::fmt::Write;
use std::path::Path;
use std::sync::Once;
use std::time::Duration;
use zeroize::Zeroizing;

/// SQLite lets other threads go on before SQLCipher has prepared itself, and
/// until then every key is refused. So nobody goes on before the first is done.
fn prepare() {
    static PREPARED: Once = Once::new();
    PREPARED.call_once(|| {
        // SAFETY: may be called at any time. A failure shows when opening.
        unsafe { ffi::sqlite3_initialize() };
    });
}

/// Opens and unlocks the database. The file must already exist so that it
/// carries our permissions, which SQLite copies to the WAL and shm files.
pub(crate) fn open(path: &Path, key: &Key) -> R<Connection> {
    prepare();
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_secs(10))?;
    // Plain SQLite would silently ignore the key and write plaintext.
    let version = db.query_row("PRAGMA cipher_version", [], |r| r.get::<_, String>(0));
    if version.unwrap_or_default().is_empty() {
        return Err(failed("Database encryption is not available in this build.").into());
    }
    unlock(&db, key)?;
    db.execute_batch("PRAGMA cipher_memory_security = ON; PRAGMA temp_store = MEMORY;")?;
    // The first real read is what tests the key.
    db.query_row("SELECT count(*) FROM sqlite_master", [], |_| Ok(()))?;
    db.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = FULL;
         PRAGMA fullfsync = ON;
         PRAGMA checkpoint_fullfsync = ON;
         PRAGMA foreign_keys = ON;
         PRAGMA secure_delete = ON;",
    )?;
    Ok(db)
}

/// Uses the C function rather than `PRAGMA key` so the key never becomes SQL
/// text, which would be copied into buffers nobody wipes.
fn unlock(db: &Connection, key: &Key) -> R<()> {
    let mut raw = Zeroizing::new(String::with_capacity(67));
    raw.push_str("x'");
    for byte in key.bytes() {
        let _ = write!(raw, "{byte:02x}");
    }
    raw.push('\'');
    // SAFETY: the handle is open and SQLCipher copies the key before returning.
    let status = unsafe { ffi::sqlite3_key(db.handle(), raw.as_ptr().cast(), raw.len() as i32) };
    if status == ffi::SQLITE_OK {
        Ok(())
    } else {
        Err(wrong_key().into())
    }
}

/// The snake_case name serde gives a unit enum variant.
pub(crate) fn name_of<T: Serialize>(value: &T) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(s)) => s,
        _ => unreachable!("only unit enum variants are stored by name"),
    }
}

/// Reads a column written by [`name_of`].
pub(crate) fn named<T: DeserializeOwned>(row: &Row, column: usize) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    serde_json::from_value(serde_json::Value::String(text)).map_err(|_| unreadable(column))
}

pub(crate) fn json<T: DeserializeOwned>(row: &Row, column: usize) -> rusqlite::Result<T> {
    let text: String = row.get(column)?;
    // serde's message may quote the content, so it is dropped.
    serde_json::from_str(&text).map_err(|_| unreadable(column))
}

pub(crate) fn unreadable(column: usize) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(column, Type::Text, "unreadable value".into())
}

pub(crate) fn to_json<T: Serialize>(value: &T) -> R<String> {
    serde_json::to_string(value)
        .map_err(|_| md_types::AppError::internal("A value could not be saved.").into())
}
