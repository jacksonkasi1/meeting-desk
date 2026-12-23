use crate::SecretStore;
use md_types::{AppError, ErrorCode, Result};
use security_framework::access_control::{ProtectionMode, SecAccessControl};
use security_framework::base::Error;
use security_framework::passwords::{
    delete_generic_password_options, generic_password, set_generic_password_options,
    PasswordOptions,
};
use zeroize::Zeroizing;

const SERVICE: &str = "com.meetingdesk.app";
/// The person closed the password window, chose Deny, or the password was
/// wrong too often.
const NOT_ALLOWED: [i32; 2] = [-128, -25293];
const ITEM_NOT_FOUND: i32 = -25300;
/// The data protection keychain needs a signed app with an application
/// identifier; development builds do not have one.
const MISSING_ENTITLEMENT: i32 = -34018;

/// Items live in the data protection keychain, readable only while this Mac
/// is unlocked and never synchronised. Builds without the entitlement fall
/// back to the login keychain, which is also local but has no per-item
/// "this device only" rule.
#[derive(Default)]
pub struct KeychainStore;

fn protected(name: &str) -> PasswordOptions {
    let mut options = PasswordOptions::new_generic_password(SERVICE, name);
    options.use_protected_keychain();
    options.set_access_synchronized(Some(false));
    options
}

fn login(name: &str) -> PasswordOptions {
    PasswordOptions::new_generic_password(SERVICE, name)
}

fn failed(e: Error) -> AppError {
    if NOT_ALLOWED.contains(&e.code()) {
        return AppError::new(
            ErrorCode::Encryption,
            "Your meetings are safe, but they are encrypted and macOS keeps the key. Meeting Desk needs your permission to read it.",
        )
        .with_action(
            "Choose Try Again, enter the password you use to log in to this Mac, and then choose Always Allow.",
        );
    }
    AppError::new(
        ErrorCode::Encryption,
        format!("The Keychain refused access (code {}).", e.code()),
    )
    .with_action("Unlock the Mac, allow Meeting Desk to use its Keychain item, and try again.")
}

fn absent(e: &Error) -> bool {
    matches!(e.code(), ITEM_NOT_FOUND | MISSING_ENTITLEMENT)
}

impl SecretStore for KeychainStore {
    fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
        match generic_password(protected(name)) {
            Ok(value) => return Ok(Some(Zeroizing::new(value))),
            Err(e) if absent(&e) => {}
            Err(e) => return Err(failed(e)),
        }
        match generic_password(login(name)) {
            Ok(value) => Ok(Some(Zeroizing::new(value))),
            Err(e) if e.code() == ITEM_NOT_FOUND => Ok(None),
            Err(e) => Err(failed(e)),
        }
    }

    fn set(&self, name: &str, value: &[u8]) -> Result<()> {
        let access = SecAccessControl::create_with_protection(
            Some(ProtectionMode::AccessibleWhenUnlockedThisDeviceOnly),
            0,
        )
        .map_err(failed)?;
        let mut options = protected(name);
        options.set_access_control(access);
        match set_generic_password_options(value, options) {
            Err(e) if e.code() == MISSING_ENTITLEMENT => {
                log::warn!("data protection keychain unavailable; using the login keychain");
                set_generic_password_options(value, login(name)).map_err(failed)
            }
            other => other.map_err(failed),
        }
    }

    fn delete(&self, name: &str) -> Result<()> {
        for options in [protected(name), login(name)] {
            match delete_generic_password_options(options) {
                Err(e) if !absent(&e) => return Err(failed(e)),
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "writes to the real Keychain; run by hand"]
    fn round_trip() {
        let name = format!("test-{}", uuid::Uuid::new_v4());
        let store = KeychainStore;
        assert!(store.get(&name).unwrap().is_none());
        store.set(&name, b"secret").unwrap();
        let read = store.get(&name);
        store.delete(&name).unwrap();
        assert_eq!(read.unwrap().unwrap().as_slice(), b"secret");
        assert!(store.get(&name).unwrap().is_none());
    }
}
