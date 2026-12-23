//! Plays a recording into the live preview at real speed and reports how long
//! after each sentence its words appeared.
//!
//! live <models-dir> <worker-exe> <speech-model-id> <language|auto> <wav>

use md_engine::{live::Live, Event};
use md_types::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Discard;
impl BlockWriter for Discard {
    fn write(&mut self, _: PcmBlock) -> Result<()> {
        Ok(())
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [models, worker, model, language, audio] = &args[..] else {
        eprintln!("usage: live <models-dir> <worker-exe> <speech-model-id> <language|auto> <wav>");
        std::process::exit(2);
    };
    let providers = md_inference::ModelManager::new(models.into(), worker.into()).expect("models");
    let wav = std::fs::read(audio).expect("audio");
    let data = wav
        .windows(4)
        .position(|w| w == b"data")
        .expect("a WAV file")
        + 8;
    let pcm: Vec<i16> = wav[data..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect();
    let settings = Settings {
        speech_model: model.clone(),
        ..Default::default()
    };
    let began = Instant::now();
    let events = Arc::new(move |e| {
        let Event::Live(t) = e else { return };
        let now = began.elapsed().as_secs_f32();
        match t.lines.first() {
            Some(l) => println!(
                "{now:6.1} s  {} [{:5.1}] {}",
                if l.settled { "done " } else { "draft" },
                l.start_ms as f32 / 1000.0,
                l.text
            ),
            None => println!(
                "{now:6.1} s  {:?} {}",
                t.state,
                t.message.unwrap_or_default()
            ),
        }
    });
    let (live, mut writers) = Live::start(
        "live",
        Some(language.clone()).filter(|l| l != "auto"),
        vec![Box::new(Discard)],
        Arc::new(providers),
        settings,
        events,
        |_| (),
    );
    for (i, chunk) in pcm.chunks(1600).enumerate() {
        let due = Duration::from_millis(i as u64 * 100 + 100);
        std::thread::sleep(due.saturating_sub(began.elapsed()));
        writers[0].preview(i as i64 * 100_000, chunk);
    }
    for i in 0..30 {
        writers[0].preview((pcm.len() as i64 / 1600 + i) * 100_000, &[0; 1600]);
        std::thread::sleep(Duration::from_millis(100));
    }
    println!("{} lines", live.stop().lines.len());
}
