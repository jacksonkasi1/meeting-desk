//! Silences what the Mac plays while a person dictates, so that a microphone
//! near the speakers hears the voice alone. It needs no permission. Music and
//! videos go on without sound: macOS has no dependable way to pause them all.

use md_types::{AppError, Result};
use objc2_core_audio::{
    kAudioDevicePropertyMute, kAudioHardwarePropertyDefaultOutputDevice,
    kAudioObjectPropertyElementMain, kAudioObjectPropertyScopeGlobal,
    kAudioObjectPropertyScopeOutput, kAudioObjectSystemObject, AudioObjectGetPropertyData,
    AudioObjectID, AudioObjectIsPropertySettable, AudioObjectPropertyAddress,
    AudioObjectSetPropertyData,
};
use std::ptr::NonNull;

/// `kAudioHardwareServiceDeviceProperty_VirtualMainVolume`: the volume of
/// System Settings. Some outputs have this and cannot be muted.
const VOLUME: u32 = u32::from_be_bytes(*b"vmvc");

/// Silence, until dropped.
#[derive(Debug)]
pub struct Hush {
    device: AudioObjectID,
    /// The volume before, where the output cannot be muted.
    volume: Option<f32>,
}

impl Hush {
    /// `None` if nothing can be heard anyway, or the volume cannot be changed
    /// here, as with some screens.
    pub fn start() -> Option<Self> {
        let global = kAudioObjectPropertyScopeGlobal;
        let output = kAudioHardwarePropertyDefaultOutputDevice;
        let device: AudioObjectID = get(kAudioObjectSystemObject as _, output, global).ok()?;
        let scope = kAudioObjectPropertyScopeOutput;
        if can_set(device, kAudioDevicePropertyMute) {
            let muted: u32 = get(device, kAudioDevicePropertyMute, scope).ok()?;
            if muted != 0 {
                return None;
            }
            set(device, kAudioDevicePropertyMute, 1_u32).ok()?;
            return Some(Self {
                device,
                volume: None,
            });
        }
        if !can_set(device, VOLUME) {
            return None;
        }
        let volume: f32 = get(device, VOLUME, scope).ok()?;
        if volume <= 0.0 {
            return None;
        }
        set(device, VOLUME, 0.0_f32).ok()?;
        Some(Self {
            device,
            volume: Some(volume),
        })
    }
}

impl Drop for Hush {
    fn drop(&mut self) {
        let scope = kAudioObjectPropertyScopeOutput;
        let done = match self.volume {
            None => set(self.device, kAudioDevicePropertyMute, 0_u32),
            // Whoever turned it up meanwhile wants it so.
            Some(_) if get(self.device, VOLUME, scope).is_ok_and(|now: f32| now > 0.0) => Ok(()),
            Some(volume) => set(self.device, VOLUME, volume),
        };
        if done.is_err() {
            log::warn!("the sound could not be turned on again");
        }
    }
}

/// Values of the properties above: plain numbers of four bytes.
trait Number: Copy + Default {}
impl Number for u32 {}
impl Number for f32 {}

const SIZE: u32 = 4;

fn at(selector: u32, scope: u32) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: scope,
        mElement: kAudioObjectPropertyElementMain,
    }
}

fn check(status: i32) -> Result<()> {
    if status == 0 {
        Ok(())
    } else {
        Err(AppError::internal("The sound output did not answer."))
    }
}

fn get<T: Number>(object: AudioObjectID, selector: u32, scope: u32) -> Result<T> {
    let (mut address, mut size, mut value) = (at(selector, scope), SIZE, T::default());
    // SAFETY: all point to live values, and the result has four bytes.
    check(unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast(),
        )
    })?;
    Ok(value)
}

fn set<T: Number>(device: AudioObjectID, selector: u32, mut value: T) -> Result<()> {
    let mut address = at(selector, kAudioObjectPropertyScopeOutput);
    // SAFETY: as in `get`; the value is only read.
    check(unsafe {
        AudioObjectSetPropertyData(
            device,
            NonNull::from(&mut address),
            0,
            std::ptr::null(),
            SIZE,
            NonNull::from(&mut value).cast(),
        )
    })
}

fn can_set(device: AudioObjectID, selector: u32) -> bool {
    let (mut address, mut can) = (at(selector, kAudioObjectPropertyScopeOutput), 0);
    // SAFETY: both point to live values.
    let status = unsafe {
        AudioObjectIsPropertySettable(device, NonNull::from(&mut address), NonNull::from(&mut can))
    };
    status == 0 && can != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard() -> (u32, f32) {
        let system = kAudioObjectSystemObject as _;
        let output = kAudioHardwarePropertyDefaultOutputDevice;
        let device = get(system, output, kAudioObjectPropertyScopeGlobal).unwrap();
        let scope = kAudioObjectPropertyScopeOutput;
        (
            get(device, kAudioDevicePropertyMute, scope).unwrap_or(0),
            get(device, VOLUME, scope).unwrap_or(1.0),
        )
    }

    #[test]
    #[ignore = "silences this Mac for a moment"]
    fn it_is_silent_until_dropped() {
        let before = heard();
        let hush = Hush::start().expect("an output that is on and can be silenced");
        std::thread::sleep(std::time::Duration::from_millis(150));
        let (muted, volume) = heard();
        assert!(muted == 1 || volume == 0.0);
        assert!(Hush::start().is_none(), "silent already");
        drop(hush);
        std::thread::sleep(std::time::Duration::from_millis(150));
        assert_eq!(heard(), before);
    }
}
