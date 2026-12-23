use md_types::Result;
use std::collections::HashMap;
use std::sync::Mutex;
use zeroize::Zeroizing;

pub(crate) const DATABASE_KEY: &str = "database-key";
pub(crate) const AUDIO_WRAPPING_KEY: &str = "audio-wrapping-key";

/// Where long-lived keys are kept.
pub trait SecretStore: Send + Sync {
    /// `None` means the item definitely does not exist; a locked or refused
    /// store must return an error, or the caller would create a new key.
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>>;
    fn set(&self, name: &str, value: &[u8]) -> Result<()>;
    /// Deleting a missing item succeeds.
    fn delete(&self, name: &str) -> Result<()>;
}

/// Keeps secrets in this process only. For tests and the development harness.
#[derive(Default)]
pub struct MemorySecretStore(Mutex<HashMap<String, Zeroizing<Vec<u8>>>>);

impl MemorySecretStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl SecretStore for MemorySecretStore {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
        Ok(crate::store::lock(&self.0).get(name).cloned())
    }

    fn set(&self, name: &str, value: &[u8]) -> Result<()> {
        crate::store::lock(&self.0).insert(name.into(), Zeroizing::new(value.to_vec()));
        Ok(())
    }

    fn delete(&self, name: &str) -> Result<()> {
        crate::store::lock(&self.0).remove(name);
        Ok(())
    }
}
