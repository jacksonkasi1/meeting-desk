//! Model catalogue, installation and isolated local inference.
//!
//! The host half ([`ModelManager`]) runs in the application. Models run in a
//! child process, started from the same executable ([`worker_main`]) or from one
//! of the `md-worker-` programs beside it, which has no network and cannot
//! write files. See docs/model-management.md.

mod catalogue;
mod host;
mod worker;

use md_worker_core::protocol;

pub use host::{ModelManager, WorkerStats};
pub use worker::worker_main;

/// Applies the worker sandbox to the calling process, then reports whether it
/// can still reach `address` and create `file`. For the isolation test only.
#[doc(hidden)]
pub fn sandbox_probe(address: std::net::SocketAddr, file: &std::path::Path) -> (bool, bool) {
    md_worker_core::sandbox::probe(address, file)
}
