//! Confines the worker before it opens a model file.

use md_types::{AppError, Result};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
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
///
/// With `core_ml`, the files Core ML writes while it loads a model are let
/// through, until [`seal`]. They hold the model prepared for this Mac, without
/// which a start takes 20 s instead of one.
pub fn enter(model_dir: &Path, core_ml: bool) -> Result<()> {
    apply(Some(model_dir), core_ml)?;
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

/// From here on no file can receive a single byte, whatever the profile
/// allows. Cannot be undone. Called before the first sound arrives.
pub fn seal() -> Result<()> {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: plain calls with a valid pointer. Without ignoring the signal a
    // refused write would end the process instead of failing.
    unsafe {
        libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        if libc::setrlimit(libc::RLIMIT_FSIZE, &none) != 0 {
            return Err(not_isolated());
        }
    }
    Ok(())
}

/// For preparing a package, before any audio exists: it may read the package
/// and write to the target's folder and the temporary folder, nothing else.
pub fn enter_to_prepare(package: &Path, target: &Path) -> Result<()> {
    let folder = target.parent().ok_or_else(not_isolated)?;
    let temporary = std::env::temp_dir();
    let rules = [
        format!("(allow file-read-data (subpath {}))", quoted(package)?),
        format!("(allow file-read-data (subpath {}))", quoted(folder)?),
        format!("(allow file-write* (subpath {}))", quoted(folder)?),
        format!("(allow file-write* (subpath {}))", quoted(&temporary)?),
    ];
    confine(&rules.join("\n"))
}

fn not_isolated() -> AppError {
    AppError::internal("The transcription worker could not be isolated, so it was not used")
}

/// The sandbox compares real paths.
fn quoted(path: &Path) -> Result<String> {
    let path = path.canonicalize().map_err(|_| not_isolated())?;
    let path = path.to_str().ok_or_else(not_isolated)?;
    let path = path.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!("\"{path}\""))
}

/// Where Core ML keeps prepared models: a folder named after the application,
/// or after the executable when it runs by itself.
pub fn prepared_models() -> Option<PathBuf> {
    let owner = match own_bundle() {
        Some(_) => "com.meetingdesk.app".into(),
        None => std::env::current_exe().ok()?.file_name()?.to_owned(),
    };
    let caches = std::env::home_dir()?.join("Library/Caches");
    Some(caches.join(owner).join("com.apple.e5rt.e5bundlecache"))
}

/// The application itself, which stands in the home folder when it was
/// installed there. Its parts, such as GPU code, are found by looking inside.
fn own_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let contents = exe.parent()?.parent()?;
    let bundle = contents.parent()?;
    let is_app = contents.ends_with("Contents") && bundle.extension().is_some_and(|e| e == "app");
    is_app.then(|| bundle.to_path_buf())
}

fn apply(model_dir: Option<&Path>, core_ml: bool) -> Result<()> {
    // The operation must be named exactly as in the profile: a wildcard does
    // not override a specific rule.
    let mut rules = String::new();
    for dir in model_dir.into_iter().chain(own_bundle().as_deref()) {
        rules.push_str(&format!(
            "(allow file-read-data (subpath {}))\n",
            quoted(dir)?
        ));
    }
    if core_ml {
        let cache = prepared_models().ok_or_else(not_isolated)?;
        std::fs::create_dir_all(&cache).map_err(|_| not_isolated())?;
        let cache = quoted(&cache)?;
        rules.push_str(&format!(
            "(allow file-read-data (subpath {cache}))\n(allow file-write* (subpath {cache}))\n"
        ));
        rules.push_str(&format!(
            "(allow file-write* (require-all (subpath {}) (regex #\"/(payload-[0-9a-f]+[.]bin$|com[.]apple[.]MetalPerformanceShadersGraph(/|$)|TemporaryItems(/NSIRD_|$))\")))\n",
            quoted(&std::env::temp_dir())?
        ));
    }
    confine(&rules)
}

#[cfg(target_os = "macos")]
fn confine(rules: &str) -> Result<()> {
    use std::ffi::{c_char, c_int, CString};
    extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
        fn sandbox_free_error(error: *mut c_char);
    }
    let profile = format!("{PROFILE}{rules}");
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
fn confine(_: &str) -> Result<()> {
    Err(not_isolated())
}

pub fn probe(address: SocketAddr, file: &Path) -> (bool, bool) {
    if apply(None, false).is_err() {
        return (true, true);
    }
    let network = std::net::TcpStream::connect_timeout(&address, Duration::from_secs(1)).is_ok();
    (network, std::fs::File::create(file).is_ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// In a child, because it cannot be undone.
    #[test]
    fn nothing_can_be_written_after_sealing() {
        let path = std::env::temp_dir().join(format!("md-seal-{}", std::process::id()));
        let mut file = std::fs::File::create(&path).unwrap();
        file.write_all(b"before").unwrap();
        // SAFETY: the child only makes system calls and leaves without
        // running anything of the parent's.
        let status = unsafe {
            let child = libc::fork();
            if child == 0 {
                let sealed = seal().is_ok();
                let refused = file.write(b"after").is_err();
                libc::_exit(i32::from(!(sealed && refused)));
            }
            let mut status = 0;
            libc::waitpid(child, &mut status, 0);
            status
        };
        let kept = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(libc::WIFEXITED(status) && libc::WEXITSTATUS(status) == 0);
        assert_eq!(kept, b"before");
    }
}
