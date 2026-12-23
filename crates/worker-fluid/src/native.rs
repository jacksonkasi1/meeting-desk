//! The C interface of native/fluid.

use md_types::{AppError, ErrorCode, Result};
use serde::de::DeserializeOwned;

#[cfg(engine)]
mod linked {
    use std::ffi::{c_char, c_int};
    extern "C" {
        pub fn md_fluid_load(kind: *const c_char, folder: *const c_char) -> c_int;
        pub fn md_fluid_transcribe(
            samples: *const f32,
            count: isize,
            language: *const c_char,
            out: *mut *mut c_char,
        ) -> c_int;
        pub fn md_fluid_listen(
            samples: *const f32,
            count: isize,
            language: *const c_char,
            new_line: bool,
            out: *mut *mut c_char,
        ) -> c_int;
        pub fn md_fluid_turns(samples: *const f32, count: isize, out: *mut *mut c_char) -> c_int;
        pub fn md_fluid_cancel();
        pub fn md_fluid_compile(package: *const c_char, target: *const c_char) -> c_int;
        pub fn free(pointer: *mut std::ffi::c_void);
    }
}

pub fn load(kind: &str, folder: &str) -> Result<()> {
    #[cfg(engine)]
    {
        let (kind, folder) = (text(kind)?, text(folder)?);
        // SAFETY: two NUL-terminated strings that outlive the call.
        check(unsafe { linked::md_fluid_load(kind.as_ptr(), folder.as_ptr()) })
    }
    #[cfg(not(engine))]
    missing(&[kind, folder])
}

pub fn compile(package: &str, target: &str) -> Result<()> {
    #[cfg(engine)]
    {
        let (package, target) = (text(package)?, text(target)?);
        // SAFETY: as above.
        check(unsafe { linked::md_fluid_compile(package.as_ptr(), target.as_ptr()) })
    }
    #[cfg(not(engine))]
    missing(&[package, target])
}

pub fn transcribe<T: DeserializeOwned>(samples: &[f32], language: &str) -> Result<T> {
    #[cfg(engine)]
    {
        let language = text(language)?;
        // SAFETY: the samples and the string outlive the call.
        answer(|out| unsafe {
            let count = samples.len() as isize;
            linked::md_fluid_transcribe(samples.as_ptr(), count, language.as_ptr(), out)
        })
    }
    #[cfg(not(engine))]
    missing(&(samples, language))
}

pub fn listen<T: DeserializeOwned>(samples: &[f32], language: &str, new_line: bool) -> Result<T> {
    #[cfg(engine)]
    {
        let language = text(language)?;
        // SAFETY: as above.
        answer(|out| unsafe {
            let count = samples.len() as isize;
            linked::md_fluid_listen(samples.as_ptr(), count, language.as_ptr(), new_line, out)
        })
    }
    #[cfg(not(engine))]
    missing(&(samples, language, new_line))
}

pub fn turns<T: DeserializeOwned>(samples: &[f32]) -> Result<T> {
    #[cfg(engine)]
    // SAFETY: as above.
    return answer(|out| unsafe {
        linked::md_fluid_turns(samples.as_ptr(), samples.len() as isize, out)
    });
    #[cfg(not(engine))]
    missing(samples)
}

pub fn cancel() {
    #[cfg(engine)]
    // SAFETY: takes nothing and may be called from any thread.
    unsafe {
        linked::md_fluid_cancel()
    }
}

#[cfg(not(engine))]
fn missing<T, A: ?Sized>(_: &A) -> Result<T> {
    Err(AppError::new(
        ErrorCode::ModelIncompatible,
        "This build cannot run models of FluidVoice",
    ))
}

#[cfg(engine)]
fn text(value: &str) -> Result<std::ffi::CString> {
    std::ffi::CString::new(value).map_err(|_| AppError::internal("Unexpected text"))
}

#[cfg(engine)]
fn check(code: i32) -> Result<()> {
    match code {
        0 => Ok(()),
        1 => Err(AppError::new(
            ErrorCode::ModelIncompatible,
            "This model needs a newer Mac or a newer version of macOS",
        )
        .with_action("Choose another model")),
        3 => Err(AppError::internal("This model cannot do that")),
        4 => Err(AppError::cancelled()),
        _ => Err(
            AppError::new(ErrorCode::ModelCorrupted, "The model could not be used")
                .with_action("Remove the model and add it again"),
        ),
    }
}

/// Reads the reply and wipes it, because it holds what was said.
#[cfg(engine)]
fn answer<T: DeserializeOwned>(call: impl FnOnce(*mut *mut std::ffi::c_char) -> i32) -> Result<T> {
    use zeroize::Zeroize;
    let mut out = std::ptr::null_mut();
    check(call(&mut out))?;
    if out.is_null() {
        return Err(AppError::internal("The model gave no answer"));
    }
    // SAFETY: on success the engine hands over one NUL-terminated string from
    // malloc, which nobody else uses.
    unsafe {
        let length = std::ffi::CStr::from_ptr(out).to_bytes().len();
        let bytes = std::slice::from_raw_parts_mut(out.cast::<u8>(), length);
        let read = serde_json::from_slice(bytes);
        bytes.zeroize();
        linked::free(out.cast());
        read.map_err(|_| AppError::internal("The model's answer was not readable"))
    }
}
