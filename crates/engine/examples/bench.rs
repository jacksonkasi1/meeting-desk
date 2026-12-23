//! Runs the complete pipeline on real files with real models and reports
//! measured time and memory. Data and keys are temporary.
//!
//! cargo run --release -p md-engine --example bench -- \
//!     <models-dir> <worker-exe> <speech-model-id> <language|auto> <audio>... \
//!     [--text] [--languages=en,hi,ta] [--import=<model file or folder>]...

use md_engine::{Engine, Event};
use md_store::{MemorySecretStore, Store};
use md_types::*;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let show_text = args.iter().any(|a| a == "--text");
    let imports: Vec<String> = args
        .iter()
        .filter_map(|a| a.strip_prefix("--import=").map(str::to_owned))
        .collect();
    let candidates: Vec<String> = args
        .iter()
        .filter_map(|a| a.strip_prefix("--languages="))
        .flat_map(|l| l.split(',').map(str::to_owned))
        .collect();
    args.retain(|a| !a.starts_with("--"));
    let [models, worker, speech, language, files @ ..] = args.as_slice() else {
        return Err("see the usage at the top of bench.rs".into());
    };
    let dir = tempfile::tempdir()?;
    let store = Store::open(dir.path(), Arc::new(MemorySecretStore::new()))?;
    store.save_settings(&Settings {
        speech_model: speech.clone(),
        retention: RetentionPolicy::Keep,
        candidate_languages: candidates,
        ..Default::default()
    })?;
    let providers = md_inference::ModelManager::new(models.into(), worker.into())?;
    for path in imports {
        let begun = Instant::now();
        let model = providers.import(Path::new(&path))?;
        println!(
            "imported {} in {:.1} s",
            model.descriptor.id,
            begun.elapsed().as_secs_f32()
        );
    }
    let events = Arc::new(|e: Event| {
        if let Event::Notice(n) = e {
            eprintln!("notice: {}", n.message);
        }
    });
    let engine = Engine::start(store, Arc::new(providers), events)?;
    let language = Some(language.clone()).filter(|l| l != "auto");

    for file in files {
        let begun = Instant::now();
        let meeting = engine.import(Path::new(file), language.clone(), false)?;
        let mut stage = (JobState::Queued, Instant::now());
        let mut peak = (0u64, 0u64);
        let job = loop {
            let job = engine
                .store
                .jobs()?
                .into_iter()
                .find(|j| j.meeting_id == meeting.id);
            let job = job.ok_or("the job disappeared")?;
            if job.state != stage.0 {
                println!("  {:?}: {:.1} s", stage.0, stage.1.elapsed().as_secs_f32());
                stage = (job.state, Instant::now());
            }
            let now = memory_mb();
            peak = (peak.0.max(now.0), peak.1.max(now.1));
            if matches!(
                job.state,
                JobState::Completed | JobState::Failed | JobState::Cancelled
            ) {
                break job;
            }
            std::thread::sleep(Duration::from_millis(200));
        };
        let total = begun.elapsed().as_secs_f32();
        let t = engine.store.transcript(&meeting.id)?;
        let audio = t.meeting.duration_ms as f32 / 1000.0;
        let flagged = t.segments.iter().filter(|s| !s.review.is_empty()).count();
        println!(
            "{}: {:?}, audio {audio:.0} s, total {total:.1} s ({:.1}x real time), {} segments, {flagged} flagged, {} speakers, peak app {} MB, peak worker {} MB",
            Path::new(file).file_name().unwrap_or_default().to_string_lossy(),
            job.state,
            audio / total,
            t.segments.len(),
            t.speakers.len(),
            peak.0,
            peak.1,
        );
        if let Some(e) = job.error {
            println!("  error: {}", e.message);
        }
        if show_text {
            for s in &t.segments {
                let who = t
                    .speakers
                    .iter()
                    .find(|p| Some(&p.id) == s.speaker_id.as_ref());
                let who = who.map_or("Unknown", |p| p.name.as_str());
                let lang = s.language.as_deref().unwrap_or("-");
                println!(
                    "  {:>7.2}-{:<7.2} [{lang}] {who}: {} {:?}",
                    s.start_ms as f32 / 1e3,
                    s.end_ms as f32 / 1e3,
                    s.text,
                    s.review
                );
            }
        }
    }
    engine.shutdown();
    Ok(())
}

/// Physical footprint, which includes Metal buffers, of this process and of
/// its worker.
fn memory_mb() -> (u64, u64) {
    let me = std::process::id();
    let children = Command::new("/usr/bin/pgrep")
        .args(["-P", &me.to_string()])
        .output();
    let children = children
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let workers = children
        .lines()
        .filter_map(|l| l.parse().ok())
        .map(footprint_mb)
        .sum();
    (footprint_mb(me), workers)
}

fn footprint_mb(pid: u32) -> u64 {
    // SAFETY: an all-zero rusage_info_v2 is valid, and the kernel fills it.
    unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        let status =
            libc::proc_pid_rusage(pid as i32, libc::RUSAGE_INFO_V2, (&raw mut info).cast());
        if status == 0 {
            info.ri_phys_footprint >> 20
        } else {
            0
        }
    }
}
