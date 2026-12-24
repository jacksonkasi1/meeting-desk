//! Key combinations that work in every app. Carbon's own service, which needs
//! no permission and tells the app of these combinations and nothing else.

use std::ffi::c_void;
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

pub const COMMAND: u32 = 1 << 8;
pub const SHIFT: u32 = 1 << 9;
pub const OPTION: u32 = 1 << 11;
pub const CONTROL: u32 = 1 << 12;

const fn code(text: [u8; 4]) -> u32 {
    u32::from_be_bytes(text)
}

const KEYBOARD: u32 = code(*b"keyb");
const PRESSED: u32 = 5;
const RELEASED: u32 = 6;
const DIRECT_OBJECT: u32 = code(*b"----");
const HOT_KEY_ID: u32 = code(*b"hkid");
const OURS: u32 = code(*b"MDsk");

type Ref = *mut c_void;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct HotKeyId {
    signature: u32,
    id: u32,
}

#[repr(C)]
struct EventType {
    class: u32,
    kind: u32,
}

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> Ref;
    fn InstallEventHandler(
        target: Ref,
        handler: extern "C" fn(Ref, Ref, *mut c_void) -> i32,
        count: usize,
        types: *const EventType,
        data: *mut c_void,
        out: *mut Ref,
    ) -> i32;
    fn RegisterEventHotKey(
        code: u32,
        modifiers: u32,
        id: HotKeyId,
        target: Ref,
        options: u32,
        out: *mut Ref,
    ) -> i32;
    fn UnregisterEventHotKey(key: Ref) -> i32;
    fn GetEventKind(event: Ref) -> u32;
    fn GetEventParameter(
        event: Ref,
        name: u32,
        kind: u32,
        actual_kind: *mut u32,
        size: usize,
        actual_size: *mut usize,
        out: *mut c_void,
    ) -> i32;
}

/// Which combination, and whether it went down.
type Listener = Box<dyn Fn(u32, bool) + Send + Sync>;
static LISTENER: OnceLock<Listener> = OnceLock::new();

extern "C" fn pressed(_: Ref, event: Ref, _: *mut c_void) -> i32 {
    let mut id = HotKeyId::default();
    // SAFETY: Carbon passes a valid event of the kinds asked for, whose direct
    // object is the id given at registration.
    let (status, kind) = unsafe {
        let status = GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            std::ptr::null_mut(),
            size_of::<HotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast(),
        );
        (status, GetEventKind(event))
    };
    if status == 0 && id.signature == OURS {
        if let Some(listener) = LISTENER.get() {
            listener(id.id, kind == PRESSED);
        }
    }
    0
}

/// Once, on the main thread.
pub fn listen<T: Send + 'static>(to: Sender<T>, event: fn(u32, bool) -> T) {
    let first = LISTENER
        .set(Box::new(move |id, down| {
            let _ = to.send(event(id, down));
        }))
        .is_ok();
    if !first {
        return;
    }
    let types = [PRESSED, RELEASED].map(|kind| EventType {
        class: KEYBOARD,
        kind,
    });
    // SAFETY: the handler is a plain function that lives as long as the app.
    let status = unsafe {
        InstallEventHandler(
            GetApplicationEventTarget(),
            pressed,
            types.len(),
            types.as_ptr(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if status != 0 {
        log::warn!("shortcuts for every app are not available");
    }
}

/// Registered until it is dropped. Both on the main thread.
pub struct HotKey(Ref);

// SAFETY: the reference is only used on the main thread; see `Keys`.
unsafe impl Send for HotKey {}

impl HotKey {
    /// None when macOS refuses it, mostly because another app has it.
    pub fn new(id: u32, key: u16, modifiers: u32) -> Option<Self> {
        // Tests leave the person's keys alone.
        if cfg!(feature = "dev-harness") {
            return Some(Self(std::ptr::null_mut()));
        }
        let mut out = std::ptr::null_mut();
        let id = HotKeyId {
            signature: OURS,
            id,
        };
        // SAFETY: documented call with a valid place for the result.
        let status = unsafe {
            RegisterEventHotKey(
                u32::from(key),
                modifiers,
                id,
                GetApplicationEventTarget(),
                0,
                &mut out,
            )
        };
        (status == 0 && !out.is_null()).then_some(Self(out))
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        if self.0.is_null() {
            return;
        }
        // SAFETY: registered by `new` and released once.
        unsafe { UnregisterEventHotKey(self.0) };
    }
}
