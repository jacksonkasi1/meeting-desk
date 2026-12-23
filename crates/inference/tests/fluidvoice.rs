//! The models FluidVoice has on this Mac, through the real confined worker:
//!
//! MD_WORKERS=<App>/Contents/MacOS MD_AUDIO=<meeting.wav> \
//!   cargo test --release -p md-inference --test fluidvoice -- --ignored --nocapture
//!
//! It only reads FluidVoice's folders. The copies go to a temporary folder.

use md_inference::ModelManager;
use md_types::*;
use std::path::PathBuf;
use std::time::Instant;

fn pcm(path: &str) -> Vec<i16> {
    let data = std::fs::read(path).unwrap();
    let samples = data[44..].as_chunks::<2>().0.iter();
    samples.map(|b| i16::from_le_bytes(*b)).collect()
}

#[test]
#[ignore = "needs FluidVoice's models"]
fn every_model_of_fluidvoice_works() {
    let dir = tempfile::tempdir().unwrap();
    let workers = PathBuf::from(std::env::var("MD_WORKERS").unwrap());
    let sound = pcm(&std::env::var("MD_AUDIO").unwrap());
    let home = PathBuf::from(std::env::var("HOME").unwrap());
    let manager = ModelManager::new(dir.path().join("models"), workers.join("app")).unwrap();
    let none = CancelToken::default();
    let options = TranscribeOptions {
        candidate_languages: vec!["en".into(), "hi".into(), "ta".into()],
        ..Default::default()
    };
    let found = manager.local_models(&home);
    println!("{found:#?}");
    let only = std::env::var("MD_ONLY").unwrap_or_default();
    let of_fluid = found
        .models
        .iter()
        .filter(|m| m.app == "FluidVoice" && m.name.contains(&only));
    let mut tried = 0;
    for model in of_fluid {
        tried += 1;
        let began = Instant::now();
        let info = manager.add_local(&home, &model.id).unwrap();
        let id = &info.descriptor.id;
        println!("== {} added in {:?}", info.descriptor.name, began.elapsed());
        let began = Instant::now();
        manager.validate_activation(id).unwrap();
        println!("   checked and loaded in {:?}", began.elapsed());
        manager.unload(id).unwrap();
        let began = Instant::now();
        manager.validate_activation(id).unwrap();
        println!("   and again in {:?}", began.elapsed());
        if model.purpose == ModelPurpose::SpeakerDiarization {
            let mut speakers = manager.diarizer(id).unwrap();
            let began = Instant::now();
            let turns = speakers.diarize(&sound, None, &none).unwrap();
            println!("   {} turns in {:?}", turns.len(), began.elapsed());
            for t in &turns {
                println!("   {} {}-{}", t.speaker, t.start_ms, t.end_ms);
            }
            assert!(turns.len() > 1);
            continue;
        }
        let mut speech = manager.speech_to_text(id, true).unwrap();
        speech
            .transcribe(&sound[..16_000], &options, &none)
            .unwrap();
        let clip = &sound[..sound.len().min(28 * 16_000)];
        let began = Instant::now();
        let said = speech.transcribe(clip, &options, &none).unwrap();
        println!("   28 s in {:?}", began.elapsed());
        for s in &said {
            println!("   {:?} {}", s.language, s.text);
            let joined: String = s.words.iter().map(|w| w.text.as_str()).collect();
            assert_eq!(
                joined.split_whitespace().count(),
                s.text.split_whitespace().count()
            );
        }
        assert!(said[0]
            .text
            .to_lowercase()
            .contains("quarterly risk report"));
        for (i, step) in clip[..8 * 16_000].chunks(4_800).enumerate() {
            let began = Instant::now();
            let line = speech.listen(step, &options, i == 0, &none).unwrap();
            let Some(line) = line else { break };
            println!(
                "   {:.1} s {:?} {line}",
                (i + 1) as f32 * 0.3,
                began.elapsed()
            );
        }
    }
    for w in manager.workers() {
        println!("{w:?}");
    }
    assert!(tried > 0, "FluidVoice has no models on this Mac");
}
