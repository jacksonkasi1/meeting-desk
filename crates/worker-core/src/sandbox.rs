//! Confines the worker before it opens a model file.

use md_types::{AppError, Result};
use std::net::SocketAddr;
use std::path::Path;
use std::time::Duration;

// `allow default` because Metal needs many undocumented services that change
// between macOS releases. The rules below remove what a model must never do.
#[cfg(target_os = "macos")]
const PROFILE: &str = r#"(version 1)
(allow default)
(deny network*)
(deny file-write*)
(deny process-exec*)
(deny process-fork)
(deny appleevent-send)
(deny mach-lookup
  (global-name "com.apple.nsurlsessiond")
  (global-name "com.apple.pasteboard.1")
  (global-name "com.apple.coreservices.launchservicesd")
  (global-name "com.apple.SecurityServer")
  (global-name "com.apple.securityd.xpc"))
(deny file-read-data (subpath "/Users") (subpath "/Volumes"))
"#;

/// Cannot be undone for the life of the process. Fails closed: the model is
/// not loaded unless a connection and a write are seen to be refused.
pub fn enter(model_dir: &Path) -> Result<()> {
    apply(Some(model_dir))?;
    let discard: SocketAddr = ([127, 0, 0, 1], 9).into();
    let network = std::net::TcpStream::connect_timeout(&discard, Duration::from_millis(200));
    let write = std::fs::File::create("/private/tmp/.meeting-desk-worker-check");
    let refused = |error: &std::io::Error| error.raw_os_error() == Some(libc::EPERM);
    if network.is_err_and(|e| refused(&e)) && write.is_err_and(|e| refused(&e)) {
        Ok(())
    } else {
        Err(not_isolated())
    }
}

fn not_isolated() -> AppError {
    AppError::internal("The transcription worker could not be isolated, so it was not used")
}

#[cfg(target_os = "macos")]
fn apply(model_dir: Option<&Path>) -> Result<()> {
    use std::ffi::{c_char, c_int, CString};
    extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
        fn sandbox_free_error(error: *mut c_char);
    }
    let mut profile = PROFILE.to_string();
    if let Some(dir) = model_dir {
        // The sandbox compares real paths. The operation must be named exactly
        // as in the profile: a wildcard does not override a specific rule.
        let dir = dir.canonicalize().map_err(|_| not_isolated())?;
        let dir = dir.to_str().ok_or_else(not_isolated)?;
        let quoted = dir.replace('\\', "\\\\").replace('"', "\\\"");
        profile.push_str(&format!("(allow file-read-data (subpath \"{quoted}\"))\n"));
    }
    let profile = CString::new(profile).map_err(|_| not_isolated())?;
    let mut error = std::ptr::null_mut();
    // SAFETY: a NUL-terminated profile and an out pointer freed below. Flags 0
    // means the string is a profile rather than a profile name.
    unsafe {
        if sandbox_init(profile.as_ptr(), 0, &mut error) != 0 {
            if !error.is_null() {
                sandbox_free_error(error);
            }
            return Err(not_isolated());
        }
    }
    Ok(())
}

#[cfg(not(target_os = "macos"))]
fn apply(_: Option<&Path>) -> Result<()> {
    Err(not_isolated())
}

pub fn probe(address: SocketAddr, file: &Path) -> (bool, bool) {
    if apply(None).is_err() {
        return (true, true);
    }
    let network = std::net::TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_ok();
    (network, std::fs::File::create(file).is_ok())
}
