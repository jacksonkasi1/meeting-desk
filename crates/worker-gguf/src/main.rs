//! Runs one GGUF speech model for Meeting Desk, which starts this program
//! with `--inference-worker`. It is of no use on its own.

mod engine;
mod script;
mod stream;
mod text;
mod whisper;
mod whisper_session;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("--inference-worker") {
        md_worker_core::serve(md_worker_core::Hooks {
            quiet: transcribe_cpp::disable_logging,
            // Listing the devices is what makes ggml compile its Metal code.
            warm_gpu: || drop(transcribe_cpp::devices()),
            core_ml: false,
            load: engine::load,
        });
    }
    eprintln!("This program is a part of Meeting Desk.");
    std::process::exit(2);
}
