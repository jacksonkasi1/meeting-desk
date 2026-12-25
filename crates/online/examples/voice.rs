//! Sends one recording (16 kHz, mono, 16 bit, WAV) through the live voice of
//! Codex and shows when its words arrive. The sound leaves this Mac and
//! counts towards the allowance: use an invented recording.
//!
//! `cargo run -p md-online --example voice -- talk.wav [seconds]`: that much
//! has waited already, as at the beginning of a recording.

use md_types::*;
use std::time::{Duration, Instant};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args().nth(1).ok_or("Name a WAV file.")?;
    let file = std::fs::read(path)?;
    let data = file
        .windows(4)
        .position(|w| w == b"data")
        .ok_or("No sound.")?
        + 8;
    let pcm: Vec<i16> = file[data..]
        .as_chunks()
        .0
        .iter()
        .map(|b| i16::from_le_bytes(*b))
        .collect();
    let cancel = CancelToken::default();
    let options = TranscribeOptions::default();
    let mut voice = md_online::voice::provider(VoiceService::Codex, None)?;

    let began = Instant::now();
    voice.transcribe(&[0; 16_000], &options, &cancel)?;
    println!("connected after {:.1} s", began.elapsed().as_secs_f32());

    let waited: usize = std::env::args().nth(2).map_or(Ok(0), |s| s.parse())?;
    let began = Instant::now();
    for (at, part) in pcm.chunks(1600).enumerate() {
        let due = began + Duration::from_millis(100 * at.saturating_sub(waited * 10) as u64);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
        if let Some(text) = voice.listen(part, &options, at == 0, &cancel)? {
            if at % 5 == 4 && at >= waited * 10 {
                println!("{:4.1} s  {text}", began.elapsed().as_secs_f32());
            }
        }
    }
    let spoken = began.elapsed();
    for said in voice.transcribe(&pcm, &options, &cancel)? {
        println!("all: {}", said.text);
    }
    let after = began.elapsed() - spoken;
    println!("finished {:.1} s after the sound", after.as_secs_f32());
    Ok(())
}
