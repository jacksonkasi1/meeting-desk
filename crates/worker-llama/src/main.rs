//! Runs one language model for Meeting Desk, which starts this program with
//! `--inference-worker`. It is of no use on its own.

mod chat;
mod context;
mod engine;
mod live;
mod loops;
mod sampling;
mod template;
mod thinking;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--inference-worker") {
        md_worker_core::serve(md_worker_core::Hooks {
            quiet: engine::quiet,
            // Listing the devices is what makes ggml compile its Metal code.
            warm_gpu: || drop(llama_cpp_2::list_llama_ggml_backend_devices()),
            core_ml: false,
            load: engine::load,
        });
    }
    eprintln!("This program is a part of Meeting Desk.");
    std::process::exit(2);
}
