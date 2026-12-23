//! Is there room for a model right now?

use md_types::{AppError, ErrorCode, Result};

pub fn ensure(needed: u64) -> Result<()> {
    compare(needed, available(), total())
}

/// Part of the memory of idle apps that macOS makes room with, by compressing
/// it, before anything gets slow.
const YIELDS: u64 = 8;

/// Unknown figures never block a model.
fn compare(needed: u64, available: Option<u64>, total: Option<u64>) -> Result<()> {
    let gb = |bytes: u64| format!("{:.1} GB", bytes as f64 / 1e9);
    if total.is_some_and(|total| total < needed) {
        return Err(AppError::new(
            ErrorCode::InsufficientMemory,
            format!(
                "This model needs {} of memory, more than this Mac has",
                gb(needed)
            ),
        )
        .with_action("Choose a smaller model"));
    }
    match available {
        Some(free) if free + total.unwrap_or(0) / YIELDS < needed => Err(AppError::new(
            ErrorCode::InsufficientMemory,
            format!(
                "This model needs {} of memory and {} is available",
                gb(needed),
                gb(free)
            ),
        )
        .with_action("Close other apps, or choose a smaller model")),
        _ => Ok(()),
    }
}

/// Everything except wired, compressed and application memory, which is how
/// Activity Monitor arrives at "Memory Used". File caches count as available.
#[cfg(target_os = "macos")]
#[allow(deprecated)] // libc points to another crate for these two calls.
fn available() -> Option<u64> {
    // SAFETY: the kernel fills a zeroed struct whose size is passed along.
    let stats = unsafe {
        let mut stats: libc::vm_statistics64 = std::mem::zeroed();
        let mut count = libc::HOST_VM_INFO64_COUNT;
        let status = libc::host_statistics64(
            libc::mach_host_self(),
            libc::HOST_VM_INFO64,
            (&raw mut stats).cast(),
            &mut count,
        );
        (status == libc::KERN_SUCCESS).then_some(stats)?
    };
    let application =
        u64::from(stats.internal_page_count).saturating_sub(stats.purgeable_count.into());
    let used = application + u64::from(stats.wire_count) + u64::from(stats.compressor_page_count);
    // SAFETY: a plain query.
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    Some(total()?.saturating_sub(used * page))
}

#[cfg(target_os = "macos")]
fn total() -> Option<u64> {
    let mut value = 0u64;
    let mut size = std::mem::size_of::<u64>();
    // SAFETY: `size` describes `value`.
    let status = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut value).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (status == 0 && value > 0).then_some(value)
}

#[cfg(not(target_os = "macos"))]
fn available() -> Option<u64> {
    None
}

#[cfg(not(target_os = "macos"))]
fn total() -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_only_when_known_to_be_short() {
        const GB: u64 = 1_000_000_000;
        let model = 43 * GB / 10;
        assert!(compare(model, Some(5 * GB), Some(8 * GB)).is_ok());
        assert!(compare(model, None, None).is_ok());
        let idle_apps_yield = compare(model, Some(4 * GB), Some(24 * GB));
        assert!(idle_apps_yield.is_ok());
        for error in [
            compare(model, Some(3 * GB), Some(8 * GB)),
            compare(model, Some(GB), Some(24 * GB)),
            compare(9 * GB, Some(7 * GB), Some(8 * GB)),
        ] {
            assert_eq!(error.unwrap_err().code, ErrorCode::InsufficientMemory);
        }
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn figures_are_plausible() {
        let (free, all) = (available().unwrap(), total().unwrap());
        assert!(free > 0 && free < all);
    }
}
