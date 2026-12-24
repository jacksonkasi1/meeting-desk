//! Real models: questions while words are shown at real speed. It prints how
//! long an answer takes and how late the live words are, with and without one.
//!
//! MD_MODELS=<folder of models> MD_WORKER=<target>/debug/md-worker \
//!   MD_SPEECH=<16 kHz mono WAV of two minutes> [MD_LISTENS=<speech model>] \
//!   [MD_MODEL=<summary model>] \
//!   cargo test --release -p md-engine --lib live_test -- --ignored --nocapture

use super::*;
use crate::assistant::LiveWords;
use crate::live::Live;
use crate::speakers::Side;
use md_inference::ModelManager;
use md_store::{MemorySecretStore, NewMeeting};
use std::collections::BTreeMap;

struct Discard;

impl BlockWriter for Discard {
    fn write(&mut self, _: PcmBlock) -> Result<()> {
        Ok(())
    }
}

/// For each line its beginning, and when it was first shown as settled.
type Settled = Arc<Mutex<BTreeMap<u32, (f32, f32)>>>;

fn speech(path: &str) -> Vec<i16> {
    let wav = std::fs::read(path).unwrap();
    let data = wav.windows(4).position(|w| w == b"data").unwrap() + 8;
    let bytes = wav[data..].as_chunks::<2>().0.iter();
    bytes.map(|b| i16::from_le_bytes(*b)).collect()
}

#[test]
#[ignore = "needs real models and two minutes"]
fn questions_during_a_recording() {
    let env = |name: &str| std::env::var(name).ok();
    let (models, worker) = (env("MD_MODELS").unwrap(), env("MD_WORKER").unwrap());
    let providers = Arc::new(ModelManager::new(models.into(), worker.into()).unwrap());
    let dir = tempfile::tempdir().unwrap();
    let secrets = Arc::new(MemorySecretStore::new());
    let store = Store::open(&dir.path().join("data"), secrets).unwrap();
    let settings = Settings {
        summary_model: env("MD_MODEL").unwrap_or("qwen3.5-2b".into()),
        speech_model: env("MD_LISTENS").unwrap_or("sravaani-1.5".into()),
        ..store.settings().unwrap()
    };
    store.save_settings(&settings).unwrap();
    let new = NewMeeting {
        title: "Office matters".into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: None,
        expected_speakers: None,
    };
    let made = store.create_meeting(new, RecoveryPolicy::Recoverable, &[]);
    let meeting = made.unwrap().0.id;

    let began = Instant::now();
    let since = move || began.elapsed().as_secs_f32();
    let audio_began: Arc<Mutex<Option<f32>>> = Arc::default();
    let first: Arc<Mutex<Option<f32>>> = Arc::default();
    let settled: Settled = Arc::default();
    let events: Events = {
        let (audio_began, first, settled) = (audio_began.clone(), first.clone(), settled.clone());
        Arc::new(move |event| match event {
            Event::AssistantWriting(_) => {
                lock(&first).get_or_insert(since());
            }
            Event::Live(t) => {
                if matches!(t.state, LiveState::Behind | LiveState::Off) {
                    println!("{:6.1} s  live words: {:?}", since(), t.state);
                }
                let Some(from) = *lock(&audio_began) else {
                    return;
                };
                for line in t.lines.iter().filter(|l| l.settled) {
                    let begins = from + line.start_ms as f32 / 1000.0;
                    lock(&settled).entry(line.id).or_insert((begins, since()));
                }
            }
            _ => {}
        })
    };
    let queue = Queue::new(store.clone(), providers.clone(), events.clone());
    let heard: Arc<Mutex<Option<Live>>> = Arc::default();
    let view = heard.clone();
    let writer = Writer::new(
        store.clone(),
        providers.clone(),
        events.clone(),
        queue.clone(),
        Arc::new(move || {
            lock(&view).as_ref().map(|l| LiveWords {
                running: true,
                words: l.text(),
            })
        }),
    );
    queue.spawn();
    writer.spawn();
    queue.set_recording(true);
    let room = queue.reserve_for_live();
    let track: Box<dyn BlockWriter> = Box::new(Discard);
    let (live, mut tracks) = Live::start(
        &meeting,
        Some("en".into()),
        vec![(Side::Room, track)],
        providers,
        settings,
        events,
        move |cancel| {
            room.clear(cancel);
            room
        },
    );
    *lock(&heard) = Some(live);
    while lock(&heard).as_ref().unwrap().text().state != LiveState::On {
        assert!(since() < 120.0, "the speech model did not load");
        std::thread::sleep(Duration::from_millis(50));
    }
    println!("{:6.1} s  listening", since());

    *lock(&audio_began) = Some(since());
    let pcm = speech(&env("MD_SPEECH").unwrap());
    let seconds = pcm.len() as f32 / 16_000.0;
    let player = std::thread::spawn(move || {
        let start = Instant::now();
        for (i, chunk) in pcm.chunks(1600).enumerate() {
            let due = Duration::from_millis(i as u64 * 100 + 100);
            std::thread::sleep(due.saturating_sub(start.elapsed()));
            tracks[0].preview(i as i64 * 100_000, chunk);
        }
    });
    let from = since();
    let mut answered = vec![];
    for (at, text) in [
        (0.35, "What did I miss?"),
        (0.45, "What are the pending action items?"),
        (0.6, "Summarise the discussion so far"),
        (0.75, "Translate the last discussion into Tamil"),
    ] {
        let due = from + seconds * at;
        std::thread::sleep(Duration::from_secs_f32((due - since()).max(0.0)));
        *lock(&first) = None;
        let asked = since();
        let ask = AssistantAsk {
            conversation_id: None,
            text: text.into(),
            scope: AssistantScope::Meetings {
                ids: vec![meeting.clone()],
            },
            focus: None,
        };
        let id = writer.ask_assistant(&ask).unwrap().info.id;
        let answer = loop {
            let last = store.conversation(&id).unwrap().messages.pop().unwrap();
            if matches!(last.state, MessageState::Done | MessageState::Failed { .. }) {
                break last;
            }
            assert!(since() - asked < 240.0, "no answer");
            std::thread::sleep(Duration::from_millis(20));
        };
        let begins = lock(&first).map(|f| f - asked);
        println!(
            "\n{asked:6.1} s  {text}\n   first words after {begins:.1?} s, all after {:.1} s, {:?}",
            since() - asked,
            answer.state
        );
        answer.text.lines().for_each(|l| println!("   > {l}"));
        println!("   {} sources", answer.sources.len());
        answered.push((asked, since()));
    }
    player.join().unwrap();
    std::thread::sleep(Duration::from_secs(3));
    // A sentence ends about when the next one begins.
    let lines: Vec<(f32, f32)> = lock(&settled).values().copied().collect();
    let late = lines.windows(2).map(|w| (w[0].1, w[0].1 - w[1].0));
    let busy = |at: f32| answered.iter().any(|(a, b)| (*a..*b + 1.0).contains(&at));
    let (during, without): (Vec<_>, Vec<_>) = late.partition(|(at, _)| busy(*at));
    for (name, all) in [("without an answer", without), ("during an answer", during)] {
        let all: Vec<f32> = all.into_iter().map(|(_, late)| late).collect();
        println!("{name}, seconds from the next sentence to the settled one: {all:.1?}");
    }
    let live = lock(&heard).take().unwrap();
    let text = live.stop();
    println!("{} lines shown", text.lines.len());
    queue.shutdown();
}
