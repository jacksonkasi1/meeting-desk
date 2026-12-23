//! Counts the people found in recordings, through the complete pipeline with
//! real speaker models. The words are stand-ins, so no speech model is needed.
//!
//! cargo run --release -p md-engine --example speakers -- \
//!     <models-dir> <worker-exe> <speaker-model-id, or the name of one another app has> <audio>...
//!
//! With NAME.ref beside NAME.wav (start, end, person) it also reports how much
//! of the transcript went to the right person. With NAME.computer.wav beside
//! it, it is a call: NAME.wav is the microphone, the other what the Mac played.

use md_engine::{Engine, Providers};
use md_inference::ModelManager;
use md_store::{MemorySecretStore, NewMeeting, NewTrack, Store};
use md_types::*;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

/// Writes a word for every 300 ms of speech. No two are alike, so nothing looks
/// like a repeat.
struct Mumble(ModelDescriptor, Box<dyn VoiceActivityProvider>, u32);

impl ModelProvider for Mumble {
    fn descriptor(&self) -> &ModelDescriptor {
        &self.0
    }
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn health(&self) -> Health {
        Health::Loaded
    }
}

impl SpeechToTextProvider for Mumble {
    fn transcribe(
        &mut self,
        pcm: &[i16],
        _: &TranscribeOptions,
        cancel: &CancelToken,
    ) -> Result<Vec<SpeechSegment>> {
        let mut out = Vec::new();
        for span in self.1.detect(pcm, cancel)? {
            let mut words = Vec::new();
            let mut at = span.start_ms;
            while at < span.end_ms {
                let end_ms = (at + 300).min(span.end_ms);
                self.2 += 1;
                let stop = if end_ms == span.end_ms { "." } else { "" };
                words.push(Word {
                    start_ms: at,
                    end_ms,
                    text: format!(" word{}{stop}", self.2),
                    probability: 0.9,
                });
                at = end_ms;
            }
            out.push(SpeechSegment {
                start_ms: span.start_ms,
                end_ms: span.end_ms,
                text: words.iter().map(|w| w.text.as_str()).collect(),
                language: Some("en".into()),
                words,
                no_speech_probability: 0.0,
                confidence: 0.9,
            });
        }
        Ok(out)
    }
}

struct Models(ModelManager, ModelDescriptor);

impl Providers for Models {
    fn speech(&self, _: &str, _: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        Ok(Box::new(Mumble(self.1.clone(), self.0.vad()?, 0)))
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        self.0.diarizer(id)
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        self.0.embedder(id)
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        self.0.vad()
    }
    fn knows_voices(&self, id: &str) -> bool {
        self.0.knows_voices(id)
    }
}

fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [models, worker, wanted, files @ ..] = args.as_slice() else {
        return Err("see the usage at the top of speakers.rs".into());
    };
    let manager = ModelManager::new(models.into(), worker.into())?;
    let home = std::env::home_dir().unwrap_or_default();
    let local = manager.local_models(&home).models;
    let id = match local.iter().find(|m| m.name == *wanted) {
        Some(m) => manager.add_local(&home, &m.id)?.descriptor.id,
        None => wanted.clone(),
    };
    // The pipeline would go on without speakers, and count nobody.
    drop(manager.diarizer(&id)?);
    let all = manager.models(&Settings::default());
    let any = all
        .into_iter()
        .map(|m| m.descriptor)
        .find(|d| d.purpose == ModelPurpose::SpeechToText)
        .ok_or("no speech model in the catalogue")?;
    let dir = tempfile::tempdir()?;
    let store = Store::open(dir.path(), Arc::new(MemorySecretStore::new()))?;
    store.save_settings(&Settings {
        speech_model: any.id.clone(),
        speaker_model: id,
        retention: RetentionPolicy::Keep,
        ..Default::default()
    })?;
    let engine = Engine::start(store, Arc::new(Models(manager, any)), Arc::new(|_| {}))?;
    for file in files {
        let file = Path::new(file);
        let computer = file.with_extension("computer.wav");
        let meeting = if computer.exists() {
            call(
                &engine,
                &[(file, "Microphone"), (&computer, COMPUTER_SOUND_NAME)],
            )?
        } else {
            engine.import(file, Some("en".into()), false)?
        };
        let job = loop {
            let jobs = engine.store.jobs()?;
            let job = jobs.into_iter().find(|j| j.meeting_id == meeting.id);
            let job = job.ok_or("the job disappeared")?;
            if matches!(job.state, JobState::Completed | JobState::Failed) {
                break job;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        if let Some(e) = job.error {
            println!("{}: {}", file.display(), e.message);
            continue;
        }
        let t = engine.store.transcript(&meeting.id)?;
        let mut speech: HashMap<Option<&str>, i64> = HashMap::new();
        for s in &t.segments {
            *speech.entry(s.speaker_id.as_deref()).or_default() += s.end_ms - s.start_ms;
        }
        let unknown = speech.remove(&None).unwrap_or(0);
        let mut each: Vec<i64> = speech.values().map(|ms| ms / 1000).collect();
        each.sort_unstable_by(|a, b| b.cmp(a));
        let right = std::fs::read_to_string(file.with_extension("ref"))
            .map(|r| format!(", {:.0} % right", 100.0 * right(&t, &r)))
            .unwrap_or_default();
        println!(
            "{}: {} people {each:?} s, unknown {} s{right}",
            file.file_stem().unwrap_or_default().display(),
            t.speakers.len(),
            unknown / 1000,
        );
    }
    engine.shutdown();
    Ok(())
}

/// Stores a call as a recording does: one track per side.
fn call(engine: &Engine, sides: &[(&Path, &str)]) -> Result<Meeting> {
    let store = &engine.store;
    let tracks: Vec<NewTrack> = sides
        .iter()
        .map(|(_, label)| NewTrack {
            label: (*label).into(),
            participant: None,
        })
        .collect();
    let (meeting, tracks) = store.create_meeting(
        NewMeeting {
            title: "Call".into(),
            origin: MeetingOrigin::Recorded,
            source_name: None,
            language: Some("en".into()),
            expected_speakers: None,
        },
        RecoveryPolicy::Recoverable,
        &tracks,
    )?;
    for ((file, _), track) in sides.iter().zip(&tracks) {
        let writer = store.block_writer(&meeting.id, &track.id)?;
        let mut writers = Some(vec![writer]);
        let duration = md_audio::decode_file(
            file,
            false,
            |_| Ok(writers.take().unwrap_or_default()),
            |_| {},
            &CancelToken::default(),
        )?;
        store.set_meeting_duration(&meeting.id, duration)?;
    }
    store.finish_audio(&meeting.id)?;
    engine.enqueue(&meeting.id)?;
    Ok(meeting)
}

/// Share of the time where one person speaks that went to the label this
/// person has most often.
fn right(t: &Transcript, reference: &str) -> f64 {
    let mut shared: HashMap<(&str, Option<&str>), i64> = HashMap::new();
    let mut total = 0;
    for line in reference.lines() {
        let parts: Vec<&str> = line.split('\t').collect();
        let ms = |s: &str| (s.parse::<f64>().unwrap_or(0.0) * 1000.0) as i64;
        let (start, end) = (ms(parts[0]), ms(parts[1]));
        for s in &t.segments {
            let both = end.min(s.end_ms) - start.max(s.start_ms);
            if both > 0 {
                *shared
                    .entry((parts[2], s.speaker_id.as_deref()))
                    .or_default() += both;
                total += both;
            }
        }
    }
    // One label for one person, the clearest pair first.
    let mut pairs: Vec<_> = shared.into_iter().filter(|p| p.0 .1.is_some()).collect();
    pairs.sort_by_key(|p| -p.1);
    let mut good = 0;
    while let Some(((person, label), ms)) = pairs.first().copied() {
        good += ms;
        pairs.retain(|p| p.0 .0 != person && p.0 .1 != label);
    }
    good as f64 / total.max(1) as f64
}
