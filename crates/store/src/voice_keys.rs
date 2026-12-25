//! The person's own keys for online voice services. They are read only right
//! before use, and never leave Rust.

use crate::db::name_of;
use crate::Store;
use md_types::{Result, VoiceService};
use rusqlite::OptionalExtension;
use zeroize::Zeroizing;

impl Store {
    pub fn voice_key(&self, service: VoiceService) -> Result<Option<Zeroizing<String>>> {
        self.0.read(|db| {
            let key = db
                .query_row(
                    "SELECT key FROM voice_keys WHERE service = ?1",
                    [name_of(&service)],
                    |r| r.get::<_, String>(0),
                )
                .optional()?;
            Ok(key.map(Zeroizing::new))
        })
    }

    /// None removes it.
    pub fn set_voice_key(&self, service: VoiceService, key: Option<&str>) -> Result<()> {
        self.0.write(|tx| {
            let name = name_of(&service);
            match key {
                Some(key) => tx.execute(
                    "INSERT INTO voice_keys (service, key) VALUES (?1, ?2)
                     ON CONFLICT (service) DO UPDATE SET key = excluded.key",
                    (name, key),
                )?,
                None => tx.execute("DELETE FROM voice_keys WHERE service = ?1", [name])?,
            };
            Ok(())
        })
    }
}
