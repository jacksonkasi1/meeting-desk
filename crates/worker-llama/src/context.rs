//! How much text a model can have in mind at once. More is better for long
//! meetings and costs memory, for some models ten times as much as for others.

use crate::engine::out_of_memory;
use llama_cpp_2::context::params::LlamaContextParams;
use llama_cpp_2::context::LlamaContext;
use llama_cpp_2::llama_backend::LlamaBackend;
use llama_cpp_2::model::LlamaModel;
use md_types::Result;
use md_worker_core::footprint;
use std::num::NonZeroU32;

/// Enough for about two hours of talk. Beyond it answers take minutes.
const LARGEST: u32 = 32_768;
const SMALLEST: u32 = 4096;
/// Tokens read in one go. A cancellation waits for one of these at most.
pub const STEP: usize = 512;

pub fn open(
    backend: &LlamaBackend,
    model: &'static LlamaModel,
    weights: u64,
    gpu: bool,
) -> Result<LlamaContext<'static>> {
    let limit = model.n_ctx_train().min(LARGEST);
    let create = |tokens| create(backend, model, tokens, gpu);
    if limit <= 2 * SMALLEST {
        return create(limit).ok_or_else(out_of_memory);
    }

    // The file does not say plainly what a token costs, so it is measured. The
    // first context also pays for what all of them share.
    let trial = || -> Option<(u64, u64)> {
        let _first = create(SMALLEST)?;
        let start = footprint();
        let _small = create(SMALLEST)?;
        let middle = footprint();
        let _double = create(2 * SMALLEST)?;
        let small = middle.saturating_sub(start);
        Some((small, footprint().saturating_sub(middle)))
    };
    let (small, double) = trial().ok_or_else(out_of_memory)?;
    let each = double.saturating_sub(small) / u64::from(SMALLEST);
    let fixed = small.saturating_sub(each * u64::from(SMALLEST));
    let mut tokens = fitting(total_memory(), weights + fixed, each, limit);
    loop {
        match create(tokens) {
            Some(context) => return Ok(context),
            None if tokens > SMALLEST => tokens = (tokens / 2).max(SMALLEST),
            None => return Err(out_of_memory()),
        }
    }
}

/// The rest of the Mac keeps a third of the memory, and the context takes an
/// eighth at most.
fn fitting(total: u64, taken: u64, each: u64, limit: u32) -> u32 {
    let room = (total / 3 * 2).saturating_sub(taken).min(total / 8);
    let tokens = room.checked_div(each).unwrap_or(limit.into());
    let tokens = u32::try_from(tokens).unwrap_or(limit).min(limit);
    (tokens / 1024 * 1024).max(SMALLEST)
}

fn create(
    backend: &LlamaBackend,
    model: &'static LlamaModel,
    tokens: u32,
    gpu: bool,
) -> Option<LlamaContext<'static>> {
    let mut params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(tokens))
        .with_n_batch(STEP as u32)
        .with_n_ubatch(STEP as u32)
        .with_offload_kqv(gpu)
        .with_op_offload(gpu)
        // Nothing is ever taken back, so old text beyond a model's window need
        // not be kept.
        .with_swa_full(false)
        .with_no_perf(true);
    if !gpu {
        let threads = fast_cores();
        params = params.with_n_threads(threads).with_n_threads_batch(threads);
    }
    model.new_context(backend, params).ok()
}

pub fn fast_cores() -> i32 {
    system_value::<i32>(c"hw.perflevel0.physicalcpu").map_or(4, |n| n.clamp(1, 16))
}

/// Taken for a small Mac if the system does not say.
fn total_memory() -> u64 {
    system_value::<u64>(c"hw.memsize").unwrap_or(8 << 30)
}

/// `T` must be an integer of the size the system uses for this name.
fn system_value<T: Default>(name: &std::ffi::CStr) -> Option<T> {
    let mut value = T::default();
    let mut size = std::mem::size_of::<T>();
    // SAFETY: `size` describes `value`, and the call never writes more.
    let status = unsafe {
        libc::sysctlbyname(
            name.as_ptr(),
            (&raw mut value).cast(),
            &mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    (status == 0).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_context_follows_the_memory() {
        const GB: u64 = 1 << 30;
        const KB: u64 = 1 << 10;
        // What Gemma 4 12B and Ministral 3 14B need per token.
        assert_eq!(fitting(24 * GB, 8 * GB, 16 * KB, LARGEST), LARGEST);
        assert_eq!(fitting(24 * GB, 9 * GB, 160 * KB, LARGEST), 19 * 1024);
        assert_eq!(fitting(16 * GB, 10 * GB, 160 * KB, LARGEST), SMALLEST);
        assert_eq!(fitting(24 * GB, 8 * GB, 0, LARGEST), LARGEST);
        assert_eq!(fitting(24 * GB, 8 * GB, KB, 20_000), 19 * 1024);
        assert!(total_memory() > GB && fast_cores() > 0);
    }
}
