//! Runs one model in a format of FluidVoice for Meeting Desk, which starts
//! this program with `--inference-worker`. It is of no use on its own.

mod engine;
mod native;
mod words;

fn main() {
    let mut args = std::env::args().skip(1);
    match (args.next().as_deref(), args.next(), args.next()) {
        (Some("--inference-worker"), None, None) => md_worker_core::serve(md_worker_core::Hooks {
            quiet: || {},
            warm_gpu: || {},
            core_ml: true,
            load: engine::load,
        }),
        (Some("--compile"), Some(package), Some(target)) => {
            let done = engine::compile(package.as_ref(), target.as_ref());
            std::process::exit(i32::from(done.is_err()));
        }
        _ => {
            eprintln!("This program is a part of Meeting Desk.");
            std::process::exit(2);
        }
    }
}
