//! What the Mac plays: the other people on a call, whichever app or browser it
//! runs in. A Core Audio tap mixes the sound of every app except this one, on
//! any output, and is opened through the same recorder as a microphone. It
//! records sound only, never the screen, and nothing changes for the listener.

use std::{
    ffi::{c_void, CStr},
    ptr::NonNull,
    sync::atomic::{AtomicU32, Ordering},
    sync::mpsc,
    time::Duration,
};

use block2::{Block, RcBlock};
use md_types::{AppError, ErrorCode, MicPermission, Result};
use objc2::{rc::Retained, runtime::AnyObject, AnyThread};
use objc2_core_audio::{
    kAudioAggregateDeviceIsPrivateKey, kAudioAggregateDeviceNameKey,
    kAudioAggregateDeviceTapListKey, kAudioAggregateDeviceUIDKey,
    kAudioHardwarePropertyTranslatePIDToProcessObject, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject, kAudioSubTapDriftCompensationKey,
    kAudioSubTapUIDKey, AudioHardwareCreateAggregateDevice, AudioHardwareCreateProcessTap,
    AudioHardwareDestroyAggregateDevice, AudioHardwareDestroyProcessTap,
    AudioObjectGetPropertyData, AudioObjectID, AudioObjectPropertyAddress, CATapDescription,
    CATapMuteBehavior,
};
use objc2_core_foundation::CFDictionary;
use objc2_foundation::{NSArray, NSDictionary, NSNumber, NSString};

/// Tells our own aggregate devices from microphones.
const UID_PREFIX: &str = "com.meetingdesk.computer-sound.";

/// Whether an input device is one of ours and not a microphone.
pub fn is_own_device(id: &str) -> bool {
    id.contains(UID_PREFIX)
}

/// An input device that carries the sound of the Mac, until dropped.
pub struct ComputerTap {
    tap: AudioObjectID,
    device: AudioObjectID,
    uid: String,
}

impl ComputerTap {
    pub fn new() -> Result<Self> {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let instance = COUNT.fetch_add(1, Ordering::Relaxed);
        let uid = format!("{UID_PREFIX}{}.{instance}", std::process::id());

        // Without this app: playing an old meeting must not end up in a new one.
        let own: Vec<_> = own_process().map(NSNumber::new_u32).into_iter().collect();
        let excluded = NSArray::from_retained_slice(&own);
        // SAFETY: the list holds process object numbers, as the method asks,
        // and the description is not shared with another thread.
        let description = unsafe {
            let d = CATapDescription::initStereoGlobalTapButExcludeProcesses(
                CATapDescription::alloc(),
                &excluded,
            );
            d.setName(&NSString::from_str("Meeting Desk"));
            d.setPrivate(true);
            d.setMuteBehavior(CATapMuteBehavior::Unmuted);
            d
        };
        let mut tap = 0;
        // SAFETY: a valid description and a valid place for the answer.
        check(unsafe { AudioHardwareCreateProcessTap(Some(&description), &mut tap) })?;
        let mut made = Self {
            tap,
            device: 0,
            uid,
        };
        // SAFETY: reads a property of the description.
        let tap_uid = unsafe { description.UUID() }.UUIDString();
        let composition = composition(&tap_uid, &made.uid);
        // SAFETY: NSDictionary and CFDictionary are the same object, and the
        // place for the answer is valid. On an error dropping `made` ends the tap.
        check(unsafe {
            let composition: &CFDictionary =
                &*std::ptr::from_ref::<NSDictionary<_, _>>(&composition).cast();
            AudioHardwareCreateAggregateDevice(composition, NonNull::from(&mut made.device))
        })?;
        Ok(made)
    }

    /// As the recorder knows it.
    pub fn device_id(&self) -> Result<String> {
        let devices =
            handy_recorder::list_input_devices().map_err(|e| crate::devices::app_error(&e))?;
        let ours = devices.into_iter().find(|d| d.id.ends_with(&self.uid));
        ours.map(|d| d.id).ok_or_else(unavailable)
    }
}

impl Drop for ComputerTap {
    fn drop(&mut self) {
        // SAFETY: both were made by `new` and end once.
        unsafe {
            if self.device != 0 {
                AudioHardwareDestroyAggregateDevice(self.device);
            }
            AudioHardwareDestroyProcessTap(self.tap);
        }
    }
}

fn composition(tap_uid: &NSString, uid: &str) -> Retained<NSDictionary<NSString, AnyObject>> {
    let text = |s: &CStr| NSString::from_str(&s.to_string_lossy());
    let object = |o: Retained<NSString>| Retained::<AnyObject>::from(o);
    let yes = || Retained::<AnyObject>::from(NSNumber::new_bool(true));
    let tap = NSDictionary::from_retained_objects(
        &[
            &*text(kAudioSubTapUIDKey),
            &*text(kAudioSubTapDriftCompensationKey),
        ],
        &[object(NSString::from_str(&tap_uid.to_string())), yes()],
    );
    let taps = NSArray::from_retained_slice(&[tap]);
    NSDictionary::from_retained_objects(
        &[
            &*text(kAudioAggregateDeviceNameKey),
            &*text(kAudioAggregateDeviceUIDKey),
            &*text(kAudioAggregateDeviceIsPrivateKey),
            &*text(kAudioAggregateDeviceTapListKey),
        ],
        &[
            object(NSString::from_str("Meeting Desk")),
            object(NSString::from_str(uid)),
            yes(),
            Retained::<AnyObject>::from(taps),
        ],
    )
}

/// None before this app has used audio; then it has nothing to leave out.
pub fn own_process() -> Option<AudioObjectID> {
    let address = AudioObjectPropertyAddress {
        mSelector: kAudioHardwarePropertyTranslatePIDToProcessObject,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    };
    let pid = std::process::id() as i32;
    let mut object: AudioObjectID = 0;
    let mut size = size_of::<AudioObjectID>() as u32;
    // SAFETY: every pointer is to a live local of the stated size.
    let status = unsafe {
        AudioObjectGetPropertyData(
            kAudioObjectSystemObject as AudioObjectID,
            NonNull::from(&address),
            size_of::<i32>() as u32,
            std::ptr::from_ref(&pid).cast(),
            NonNull::from(&mut size),
            NonNull::from(&mut object).cast(),
        )
    };
    (status == 0 && object != 0).then_some(object)
}

fn check(status: i32) -> Result<()> {
    if status == 0 {
        return Ok(());
    }
    log::warn!("the computer's sound could not be opened: {status}");
    Err(unavailable())
}

fn unavailable() -> AppError {
    AppError::new(
        ErrorCode::DeviceUnavailable,
        "The sound of this Mac could not be recorded.",
    )
    .with_action("Try again, or restart your Mac if it keeps happening.")
}

pub fn permission_error() -> AppError {
    AppError::new(
        ErrorCode::PermissionDenied,
        "Meeting Desk may not record the sound of this Mac.",
    )
    .with_action(
        "Allow it in System Settings, Privacy & Security, Screen & System Audio Recording.",
    )
}

type Preflight = unsafe extern "C" fn(*const c_void, *const c_void) -> i32;
type Request = unsafe extern "C" fn(*const c_void, *const c_void, &Block<dyn Fn(u8)>);

/// macOS has no public way to ask about this permission: without it a tap
/// simply delivers silence, and a call would be lost unnoticed. If a later
/// macOS drops these functions, recording goes on and only the warning is lost.
fn privacy_function(name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: opens a system library by its full path; both strings are valid.
    unsafe {
        let library = libc::dlopen(
            c"/System/Library/PrivateFrameworks/TCC.framework/TCC".as_ptr(),
            libc::RTLD_LAZY,
        );
        if library.is_null() {
            return None;
        }
        NonNull::new(libc::dlsym(library, name.as_ptr()))
    }
}

/// "System Audio Recording Only" in System Settings.
const SOUND: &str = "kTCCServiceAudioCapture";
/// "Screen & System Audio Recording", which includes the sound. The app never
/// asks for it, but someone may have allowed it.
const SCREEN_AND_SOUND: &str = "kTCCServiceScreenCapture";

/// Reads the current status. Never prompts.
pub fn computer_permission() -> MicPermission {
    match permission(SOUND) {
        MicPermission::Granted => MicPermission::Granted,
        _ if permission(SCREEN_AND_SOUND) == MicPermission::Granted => MicPermission::Granted,
        other => other,
    }
}

fn permission(service: &str) -> MicPermission {
    let Some(preflight) = privacy_function(c"TCCAccessPreflight") else {
        return MicPermission::Granted;
    };
    let service = NSString::from_str(service);
    // SAFETY: the function takes a CFString, which NSString is, and options
    // that may be null.
    let answer = unsafe {
        let preflight: Preflight = std::mem::transmute(preflight.as_ptr());
        preflight(Retained::as_ptr(&service).cast(), std::ptr::null())
    };
    match answer {
        0 => MicPermission::Granted,
        1 => MicPermission::Denied,
        _ => MicPermission::NotDetermined,
    }
}

/// Shows the macOS prompt if the person has not decided yet, and waits for the
/// answer. Never call it on the main thread. Info.plist must contain
/// `NSAudioCaptureUsageDescription`.
pub fn request_computer_permission() -> MicPermission {
    const LONGEST_WAIT: Duration = Duration::from_secs(10 * 60);
    if computer_permission() == MicPermission::NotDetermined {
        if let Some(request) = privacy_function(c"TCCAccessRequest") {
            let (tx, rx) = mpsc::channel();
            let answered = RcBlock::new(move |_granted: u8| {
                let _ = tx.send(());
            });
            let service = NSString::from_str(SOUND);
            // SAFETY: as in `permission`; the block owns what it
            // touches and is copied by the system before returning.
            unsafe {
                let request: Request = std::mem::transmute(request.as_ptr());
                request(
                    Retained::as_ptr(&service).cast(),
                    std::ptr::null(),
                    &answered,
                );
            }
            let _ = rx.recv_timeout(LONGEST_WAIT);
        }
    }
    computer_permission()
}
