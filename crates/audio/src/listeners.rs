//! Which other apps use a microphone now. macOS says so to every app: it needs
//! no permission and tells nothing of what they hear.

use crate::computer::own_process;
use md_types::{AppError, Result};
use objc2_core_audio::{
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject, kAudioProcessPropertyBundleID,
    kAudioProcessPropertyIsRunningInput, AudioObjectGetPropertyData,
    AudioObjectGetPropertyDataSize, AudioObjectID, AudioObjectPropertyAddress,
};
use objc2_core_foundation::{CFRetained, CFString};
use std::ptr::NonNull;

/// Far more than the apps of a busy Mac.
const MOST: usize = 1024;

/// The bundle identifiers of the processes with a microphone open, without
/// this app. A process can end meanwhile; it is left out then.
pub fn microphone_users() -> Result<Vec<String>> {
    let own = own_process();
    let found = processes()?
        .into_iter()
        .filter(|process| Some(*process) != own && is_listening(*process))
        .filter_map(bundle)
        .collect();
    Ok(found)
}

fn at(selector: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn processes() -> Result<Vec<AudioObjectID>> {
    let failed = || AppError::internal("macOS did not say which apps use a microphone.");
    let address = at(kAudioHardwarePropertyProcessObjectList);
    let system = kAudioObjectSystemObject as AudioObjectID;
    let mut size = 0_u32;
    // SAFETY: every pointer is to a live local.
    let status = unsafe {
        AudioObjectGetPropertyDataSize(
            system,
            NonNull::from(&address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
        )
    };
    let count = size as usize / size_of::<AudioObjectID>();
    if status != 0 || count > MOST {
        return Err(failed());
    }
    if count == 0 {
        return Ok(vec![]);
    }
    let mut list = vec![0 as AudioObjectID; count];
    // SAFETY: the list has room for `size` bytes, and macOS writes no more.
    let status = unsafe {
        AudioObjectGetPropertyData(
            system,
            NonNull::from(&address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(list.as_mut_slice()).cast(),
        )
    };
    if status != 0 {
        return Err(failed());
    }
    list.truncate(size as usize / size_of::<AudioObjectID>());
    Ok(list)
}

fn is_listening(process: AudioObjectID) -> bool {
    let mut running = 0_u32;
    let mut size = size_of::<u32>() as u32;
    // SAFETY: the property is a number of four bytes, as `size` says.
    let status = unsafe {
        AudioObjectGetPropertyData(
            process,
            NonNull::from(&at(kAudioProcessPropertyIsRunningInput)),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut running).cast(),
        )
    };
    status == 0 && running != 0
}

fn bundle(process: AudioObjectID) -> Option<String> {
    let mut text: *const CFString = std::ptr::null();
    let mut size = size_of::<*const CFString>() as u32;
    // SAFETY: the property is one CFString, which the caller has to release.
    let status = unsafe {
        AudioObjectGetPropertyData(
            process,
            NonNull::from(&at(kAudioProcessPropertyBundleID)),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut text).cast(),
        )
    };
    let text = NonNull::new(text.cast_mut()).filter(|_| status == 0)?;
    // SAFETY: it is ours to release, once.
    let text = unsafe { CFRetained::from_raw(text) }.to_string();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only reads what macOS tells; no microphone is opened.
    #[test]
    fn this_app_is_never_among_them() {
        let own = own_process();
        assert!(own.is_none_or(|own| !is_listening(own)));
        assert!(microphone_users().is_ok());
    }

    #[test]
    fn a_process_that_has_gone_is_left_out() {
        let gone = AudioObjectID::MAX;
        assert!(!is_listening(gone));
        assert_eq!(bundle(gone), None);
    }
}
