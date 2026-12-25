use crate::db::{to_json, unreadable};
use crate::error::R;
use crate::Store;
use md_types::{Result, Settings};
use rusqlite::{Connection, OptionalExtension};

const SETTINGS: &str = "settings";

impl Store {
    pub fn settings(&self) -> Result<Settings> {
        self.0.read(load)
    }

    /// Changes some of them and leaves the rest as they are at that moment, so
    /// that two changes at once cannot undo each other. Returns all of them.
    /// The folder of the recordings has `set_audio_dir`.
    pub fn change_settings(&self, change: impl Fn(&mut Settings)) -> Result<Settings> {
        self.0.write(|tx| {
            let mut settings = load(tx)?;
            let storage_path = settings.storage_path.clone();
            change(&mut settings);
            settings.storage_path = storage_path;
            save(tx, &settings)?;
            Ok(settings)
        })
    }

    /// Saves everything except `storage_path`, which only `set_audio_dir`
    /// changes because it must first prove the folder usable.
    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.0.write(|tx| {
            let storage_path = load(tx)?.storage_path;
            save(
                tx,
                &Settings {
                    storage_path,
                    ..settings.clone()
                },
            )
        })
    }
}

pub(crate) fn load(db: &Connection) -> R<Settings> {
    let saved = db
        .query_row(
            "SELECT value FROM application_settings WHERE key = ?1",
            [SETTINGS],
            |r| {
                let text: String = r.get(0)?;
                // An earlier version may have saved them: see `from_saved`.
                Settings::from_saved(&text).map_err(|_| unreadable(0))
            },
        )
        .optional()?;
    Ok(saved.unwrap_or_default())
}

pub(crate) fn save(db: &Connection, settings: &Settings) -> R<()> {
    db.execute(
        "INSERT INTO application_settings (key, value) VALUES (?1, ?2)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value",
        (SETTINGS, to_json(settings)?),
    )?;
    Ok(())
}
