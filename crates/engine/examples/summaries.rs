//! Writes real summaries, titles and a library plan, to compare models with the
//! application's own prompts and checks.
//!
//! cargo run --release -p md-engine --example summaries -- \
//!     <worker-exe> <model.gguf> <request, or ""> <talk.txt>...
//!
//! A talk has the language code on its first line and then "Name: words" lines.
//! Everything written is printed, so do not use a confidential talk.

use md_engine::Engine;
use md_inference::ModelManager;
use md_store::{MemorySecretStore, NewMeeting, NewSegment, NewSpeaker, NewTrack, Store};
use md_types::*;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [worker, model, request, talks @ ..] = args.as_slice() else {
        return Err("see the usage at the top of summaries.rs".into());
    };
    let dir = tempfile::tempdir()?;
    let manager = ModelManager::new(dir.path().join("models"), worker.into())?;
    let info = manager.import(Path::new(model))?;
    println!("== {}", info.descriptor.name);
    let store = Store::open(&dir.path().join("data"), Arc::new(MemorySecretStore::new()))?;
    store.save_settings(&Settings {
        summary_model: info.descriptor.id,
        ..Default::default()
    })?;
    let engine = Engine::start(store, Arc::new(manager), Arc::new(|_| {}))?;
    for talk in talks {
        let id = add(&engine.store, Path::new(talk))?;
        let started = Instant::now();
        engine.summarise(&id)?;
        let done = loop {
            std::thread::sleep(Duration::from_millis(50));
            let now = engine.summary(&id)?;
            if !matches!(
                now.state,
                SummaryState::Waiting | SummaryState::Writing { .. }
            ) {
                break now;
            }
        };
        let title = engine.store.meeting(&id)?.title;
        println!("\n-- {talk}: {:.1} s", started.elapsed().as_secs_f32());
        if let SummaryState::Failed { error } = done.state {
            println!("FAILED: {}", error.message);
        }
        if let Some(s) = done.summary {
            println!("title: {title}\n{}", s.overview);
            s.key_points.iter().for_each(|p| println!("  point: {p}"));
            s.decisions.iter().for_each(|d| println!("  decided: {d}"));
            for a in s.actions {
                println!("  to do: {} [{}]", a.text, a.owner.unwrap_or_default());
            }
        }
    }
    if !request.is_empty() {
        let started = Instant::now();
        let plan = engine.plan_library(request);
        println!("\n-- {request}: {:.1} s", started.elapsed().as_secs_f32());
        match plan {
            Ok(plan) => plan.changes.iter().for_each(|c| {
                println!(
                    "  {} -> {:?}, folder {:?}",
                    c.current_title, c.new_title, c.new_folder
                );
            }),
            Err(e) => println!("FAILED: {}", e.message),
        }
    }
    engine.shutdown();
    Ok(())
}

fn add(store: &Store, talk: &Path) -> std::result::Result<String, Box<dyn std::error::Error>> {
    let text = std::fs::read_to_string(talk)?;
    let (language, lines) = text
        .split_once('\n')
        .ok_or("a talk needs a language line")?;
    let name = talk.file_name().unwrap_or_default().display().to_string();
    let (meeting, _) = store.create_meeting(
        NewMeeting {
            title: talk.file_stem().unwrap_or_default().display().to_string(),
            origin: MeetingOrigin::Imported,
            source_name: Some(name),
            language: None,
            expected_speakers: None,
        },
        RecoveryPolicy::Recoverable,
        &[NewTrack {
            label: "Imported audio".into(),
            participant: None,
        }],
    )?;
    let mut people: Vec<NewSpeaker> = vec![];
    let mut segments = vec![];
    for (i, line) in lines.lines().filter(|l| !l.is_empty()).enumerate() {
        let (name, words) = line.split_once(": ").ok_or("a line needs a name")?;
        let speaker = people.iter().position(|p| p.name == name);
        let speaker = speaker.unwrap_or_else(|| {
            people.push(NewSpeaker { name: name.into() });
            people.len() - 1
        });
        let start_ms = i as i64 * 5000;
        segments.push(NewSegment {
            track_index: 0,
            start_ms,
            end_ms: start_ms + 4000,
            speaker: Some(speaker),
            text: words.into(),
            language: Some(language.trim().into()),
            review: vec![],
        });
    }
    store.replace_transcript(&meeting.id, &people, &segments, &UsedModels::default())?;
    store.set_meeting_status(&meeting.id, MeetingStatus::Ready)?;
    Ok(meeting.id)
}
