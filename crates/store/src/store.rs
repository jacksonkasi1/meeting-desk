use crate::crypto::{failed, Key};
use crate::error::{self, state, StoreError, R};
use crate::secrets::{SecretStore, AUDIO_WRAPPING_KEY, DATABASE_KEY};
use crate::{audio, db, os, schema, settings};
use md_types::{AppError, Result};
use rusqlite::{Connection, Transaction, TransactionBehavior};
use std::collections::HashMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

const DATABASE_FILE: &str = "meeting-desk.db";

/// The encrypted store. Cheap to clone; clones share one open database.
#[derive(Clone)]
pub struct Store(pub(crate) Arc<Inner>);

/// Lock order: `writers`, a writer's own key, `writer`, `reader`. The other
/// locks are never held while taking one of these.
pub(crate) struct Inner {
    pub data_dir: PathBuf,
    /// The user's chosen storage folder, as saved in the settings.
    pub storage_path: Mutex<Option<String>>,
    database_key: Key,
    secrets: Arc<dyn SecretStore>,
    writer: Mutex<Connection>,
    /// Separate so a long search never delays a recording's block writes.
    reader: Mutex<Connection>,
    wrapping_key: Mutex<Option<Key>>,
    /// Keys of `MemoryOnly` meetings, which exist nowhere else.
    pub memory_keys: Mutex<HashMap<String, Key>>,
    pub writers: Mutex<audio::Writers>,
    /// Held so a second process cannot mistake our memory-only keys for lost.
    _instance: File,
}

/// A panic while a lock is held leaves no broken state behind: transactions
/// roll back on unwind and the maps are updated in single steps.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

pub(crate) fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

impl Store {
    /// Opens or creates the store in `data_dir`. Only one may be open per
    /// directory at a time.
    pub fn open(data_dir: &Path, secrets: Arc<dyn SecretStore>) -> Result<Store> {
        let io = |e: std::io::Error| error::io(&e);
        if let Some(parent) = data_dir.parent() {
            std::fs::create_dir_all(parent).map_err(io)?;
        }
        let audio_dir = audio::default_root(data_dir);
        for dir in [data_dir, &audio_dir] {
            os::private_dir(dir).map_err(io)?;
            os::exclude_from_backup_and_search(dir);
        }

        let instance = os::private_file(&data_dir.join(".lock")).map_err(io)?;
        if instance.try_lock().is_err() {
            return Err(state("Meeting Desk is already running with this data."));
        }

        let path = data_dir.join(DATABASE_FILE);
        let existing = os::private_file(&path)
            .and_then(|f| f.metadata())
            .map_err(io)?
            .len()
            > 0;
        let database_key = load_or_create(&*secrets, DATABASE_KEY, !existing)?.ok_or_else(|| {
            failed("The database key is missing from the Keychain, so saved meetings cannot be opened.")
        })?;
        let mut writer = db::open(&path, &database_key)?;
        schema::migrate(&mut writer, schema::MIGRATIONS)?;
        let reader = db::open(&path, &database_key)?;
        let storage_path = settings::load(&reader)?.storage_path;

        let store = Store(Arc::new(Inner {
            data_dir: data_dir.to_path_buf(),
            storage_path: Mutex::new(storage_path),
            database_key,
            secrets,
            writer: Mutex::new(writer),
            reader: Mutex::new(reader),
            wrapping_key: Mutex::default(),
            memory_keys: Mutex::default(),
            writers: Mutex::default(),
            _instance: instance,
        }));
        store.mark_lost_keys()?;
        store.remove_pending_files()?;
        store.stop_unfinished_answers()?;
        // Tried again at the next start, and no reason to keep meetings closed.
        if store.remove_deleted_quick_notes().is_err() {
            log::warn!("deleted notes could not be removed");
        }
        if store.remove_unused_files().is_err() {
            log::warn!("unused pictures and files could not be removed");
        }
        Ok(store)
    }
}

impl Inner {
    pub fn read<T>(&self, f: impl FnOnce(&Connection) -> R<T>) -> Result<T> {
        f(&lock(&self.reader)).map_err(AppError::from)
    }

    /// Runs `f` in a transaction that is rolled back if it fails.
    pub fn write<T>(&self, f: impl FnOnce(&Transaction) -> R<T>) -> Result<T> {
        let mut db = lock(&self.writer);
        let run = || -> R<T> {
            let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let value = f(&tx)?;
            tx.commit()?;
            Ok(value)
        };
        run().map_err(AppError::from)
    }

    /// Copies the WAL into the database and empties it, so that deleted
    /// content does not linger there.
    pub fn truncate_wal(&self) -> Result<()> {
        let writer = lock(&self.writer);
        let _no_readers = lock(&self.reader);
        let busy = writer
            .query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |r| {
                r.get::<_, i64>(0)
            })
            .map_err(StoreError::from)?;
        if busy == 0 {
            Ok(())
        } else {
            Err(state("The database is busy. Try again."))
        }
    }

    /// An independent connection, to check what was really stored.
    pub fn fresh_connection(&self) -> Result<Connection> {
        Ok(db::open(&self.database_path(), &self.database_key)?)
    }

    pub fn database_path(&self) -> PathBuf {
        self.data_dir.join(DATABASE_FILE)
    }

    /// `create` must be false when something is already encrypted with the
    /// key: a new one would hide the loss behind a confusing failure.
    pub fn wrapping_key(&self, create: bool) -> Result<Key> {
        let mut cached = lock(&self.wrapping_key);
        if cached.is_none() {
            *cached = load_or_create(&*self.secrets, AUDIO_WRAPPING_KEY, create)?;
        }
        cached.clone().ok_or_else(|| {
            failed("The audio key is missing from the Keychain, so saved audio cannot be opened.")
        })
    }
}

fn load_or_create(secrets: &dyn SecretStore, name: &str, create: bool) -> Result<Option<Key>> {
    if let Some(bytes) = secrets.get(name)? {
        return Key::from_slice(&bytes).map(Some);
    }
    if !create {
        return Ok(None);
    }
    let key = Key::generate()?;
    secrets.set(name, key.bytes())?;
    // Data encrypted with a key that did not persist would be lost.
    match secrets.get(name)? {
        Some(stored) if stored.as_slice() == key.bytes() => Ok(Some(key)),
        _ => Err(failed("The Keychain did not keep a new key.")),
    }
}
