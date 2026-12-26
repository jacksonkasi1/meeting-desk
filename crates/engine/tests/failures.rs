//! What happens when something goes wrong, with fake models over the real
//! encrypted store and queue. A failure must be explained, must not leave a
//! partial transcript, and must not cost work that was already done.

#[allow(dead_code)]
mod support;

use md_engine::live::kept::{self, Kept};
use md_engine::{Engine, Event, Providers};
use md_store::{NewMeeting, NewTrack, Store};
use md_types::*;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use support::*;

const ANN: i16 = 20_000;
const BOB: i16 = 8_000;
const TITLE: &str = "Falcon merger";
const PARTICIPANT: &str = "Asha";
const STAGES: [JobState; 4] = [
    JobState::Preparing,
    JobState::Transcribing,
    JobState::IdentifyingSpeakers,
    JobState::Aligning,
];

/// Sentences far enough apart for a window each. They straddle the 10 s
/// blocks, and 40 of them are more than one five-minute stretch.
const SENTENCES: usize = 40;

fn sentences(count: usize) -> Vec<(u32, i16)> {
    let mut parts = vec![(9_000, 0)];
    parts.extend((0..count).flat_map(|_| [(2_000, ANN), (8_000, 0)]));
    parts
}

/// Stores a finished recording. Each part is (milliseconds, amplitude).
fn record(store: &Store, tracks: &[&[(u32, i16)]]) -> String {
    let new = NewMeeting {
        title: TITLE.into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: Some("en".into()),
        expected_speakers: None,
    };
    let labels: Vec<NewTrack> = (0..tracks.len())
        .map(|i| NewTrack {
            label: format!("Microphone {i}"),
            participant: (i == 0).then(|| PARTICIPANT.into()),
        })
        .collect();
    record_on(store, new, &labels, tracks)
}

fn record_on(
    store: &Store,
    new: NewMeeting,
    labels: &[NewTrack],
    tracks: &[&[(u32, i16)]],
) -> String {
    let (meeting, stored) = store
        .create_meeting(new, RecoveryPolicy::Recoverable, labels)
        .unwrap();
    for (parts, track) in tracks.iter().zip(&stored) {
        let samples: Vec<i16> = parts
            .iter()
            .flat_map(|&(ms, level)| {
                (0..ms * 16).map(move |i| ((f64::from(i) * 0.2).sin() * f64::from(level)) as i16)
            })
            .collect();
        let mut writer = store.block_writer(&meeting.id, &track.id).unwrap();
        for (i, block) in samples.chunks(160_000).enumerate() {
            let start_us = i as i64 * 10_000_000;
            writer
                .write(PcmBlock {
                    start_us,
                    end_us: start_us + block.len() as i64 * 1_000 / 16,
                    gap_before: false,
                    samples: block.to_vec().into(),
                })
                .unwrap();
        }
    }
    store.finish_audio(&meeting.id).unwrap();
    meeting.id
}

type Action = Box<dyn FnOnce(&Job) + Send>;

/// Runs an action on the processing thread the moment a job enters a stage.
#[derive(Clone, Default)]
struct Moment(Arc<Mutex<Option<(JobState, Action)>>>);

impl Moment {
    fn at(&self, stage: JobState, action: impl FnOnce(&Job) + Send + 'static) {
        *self.0.lock().unwrap() = Some((stage, Box::new(action)));
    }

    fn check(&self, store: &Store) {
        let thread = std::thread::current();
        if !thread.name().is_some_and(|n| n.starts_with("processing")) {
            return;
        }
        let jobs = store.jobs().unwrap();
        let mut armed = self.0.lock().unwrap();
        let reached = |stage| jobs.iter().find(|j| j.state == stage);
        let Some(job) = armed.as_ref().and_then(|(stage, _)| reached(*stage)) else {
            return;
        };
        let (_, action) = armed.take().unwrap();
        drop(armed);
        action(job);
    }
}

fn start(b: &Bench, store: Store) -> (Engine, Moment) {
    let moment = Moment::default();
    let (seen, reader) = (moment.clone(), store.clone());
    let providers = Arc::new(FakeProviders(b.fakes.clone()));
    let engine = b.start_with(store, providers, move |e| {
        if matches!(e, Event::JobsChanged) {
            seen.check(&reader);
        }
    });
    (engine, moment)
}

fn assert_private(b: &Bench, text: &str) {
    let folder = b.dir.path().to_str().unwrap();
    for secret in [TITLE, PARTICIPANT, "voice", folder, ".mdab", "/"] {
        assert!(!text.contains(secret), "{text:?} reveals {secret:?}");
    }
}

fn only_job(engine: &Engine) -> Job {
    let mut jobs = engine.store.jobs().unwrap();
    assert_eq!(jobs.len(), 1);
    jobs.remove(0)
}

/// Waits for the only job to fail and returns its error.
fn failure(b: &Bench, engine: &Engine, id: &str) -> AppError {
    let m = wait_for(engine, id, finished);
    let job = only_job(engine);
    assert_eq!(job.state, JobState::Failed, "meeting is {:?}", m.status);
    let error = job.error.unwrap();
    assert!(!error.message.is_empty());
    assert_private(b, &error.message);
    assert_private(b, error.action.as_deref().unwrap_or_default());
    error
}

fn succeed(engine: &Engine, id: &str) {
    let m = wait_for(engine, id, finished);
    assert_eq!(
        m.status,
        MeetingStatus::Ready,
        "{:?}",
        only_job(engine).error
    );
}

fn assert_no_transcript(engine: &Engine, id: &str) {
    let t = engine.store.transcript(id).unwrap();
    assert!(t.segments.is_empty() && t.speakers.is_empty());
    assert_eq!(t.meeting.status, MeetingStatus::Failed);
    assert_eq!(t.meeting.speech_model, None);
}

fn texts(engine: &Engine, id: &str) -> Vec<String> {
    let t = engine.store.transcript(id).unwrap();
    t.segments.into_iter().map(|s| s.text).collect()
}

fn windows_done(b: &Bench) -> usize {
    b.fakes.transcribed.load(Ordering::SeqCst)
}

fn block_file(store: &Store, id: &str, seq: u32) -> PathBuf {
    store
        .audio_dir()
        .join(id)
        .join(format!("t000-{seq:010}.mdab"))
}

fn change_a_byte(path: &Path) {
    let mut bytes = std::fs::read(path).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    std::fs::write(path, bytes).unwrap();
}

/// The real model manager with nothing installed; the rest is fake.
struct NothingInstalled(md_inference::ModelManager, FakeProviders);

impl Providers for NothingInstalled {
    fn speech(&self, id: &str, gpu: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        Providers::speech(&self.0, id, gpu)
    }
    fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        self.1.diarizer(id)
    }
    fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        self.1.embedder(id)
    }
    fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        self.1.vad()
    }
}

#[test]
fn a_missing_speech_model_is_reported_with_what_to_do() {
    let b = Bench::new();
    let store = b.store();
    let id = record(&store, &[&sentences(2)]);
    let models = b.dir.path().join("models");
    let manager = md_inference::ModelManager::new(models, "no-worker".into()).unwrap();
    let providers = NothingInstalled(manager, FakeProviders(b.fakes.clone()));
    let engine = b.start_with(store, Arc::new(providers), |_| {});
    engine.enqueue(&id).unwrap();

    let error = failure(&b, &engine, &id);
    assert_eq!(error.code, ErrorCode::ModelMissing);
    assert!(error.action.is_some());
    assert!(only_job(&engine).can_retry);
    assert_no_transcript(&engine, &id);
}

#[test]
fn a_model_that_will_not_load_passes_its_advice_to_the_job() {
    for (code, advice) in [
        (ErrorCode::InsufficientMemory, "Close other applications."),
        (
            ErrorCode::ModelCorrupted,
            "Remove it and download it again.",
        ),
    ] {
        let b = Bench::new();
        let engine = b.start(b.store());
        let id = record(&engine.store, &[&sentences(3)]);
        let refusal = AppError::new(code, "The model could not be loaded.").with_action(advice);
        *b.fakes.speech_load_error.lock().unwrap() = Some(refusal);
        let job = engine.enqueue(&id).unwrap();

        let error = failure(&b, &engine, &id);
        assert_eq!((error.code, error.action.as_deref()), (code, Some(advice)));
        assert_no_transcript(&engine, &id);

        *b.fakes.speech_load_error.lock().unwrap() = None;
        engine.retry(&job.id).unwrap();
        succeed(&engine, &id);
        assert_eq!(texts(&engine, &id).len(), 3);
    }
}

#[test]
fn damaged_audio_fails_clearly_and_never_gives_a_partial_transcript() {
    type Damage = fn(&Path, &Path);
    let kinds: [(&str, Damage); 4] = [
        ("changed", |block, _| change_a_byte(block)),
        ("missing", |block, _| std::fs::remove_file(block).unwrap()),
        ("shortened", |block, _| {
            let bytes = std::fs::read(block).unwrap();
            std::fs::write(block, &bytes[..bytes.len() / 2]).unwrap();
        }),
        ("swapped", |block, other| {
            let (a, b) = (std::fs::read(block).unwrap(), std::fs::read(other).unwrap());
            std::fs::write(block, b).unwrap();
            std::fs::write(other, a).unwrap();
        }),
    ];
    for (kind, damage) in kinds {
        let b = Bench::new();
        let engine = b.start(b.store());
        let id = record(&engine.store, &[&sentences(SENTENCES)]);
        // Late enough that the first stretch has already been transcribed.
        let blocks = [36, 37].map(|seq| block_file(&engine.store, &id, seq));
        let intact = blocks.clone().map(|f| std::fs::read(f).unwrap());
        damage(&blocks[0], &blocks[1]);
        let job = engine.enqueue(&id).unwrap();

        let error = failure(&b, &engine, &id);
        assert_eq!(error.code, ErrorCode::AudioCorrupted, "{kind}");
        assert!(windows_done(&b) > 0, "{kind}");
        assert_no_transcript(&engine, &id);

        for (file, bytes) in blocks.iter().zip(intact) {
            std::fs::write(file, bytes).unwrap();
        }
        engine.retry(&job.id).unwrap();
        succeed(&engine, &id);
        assert_eq!(texts(&engine, &id).len(), SENTENCES, "{kind}");
        assert_eq!(windows_done(&b), SENTENCES, "{kind}: work was repeated");
    }
}

#[test]
fn damage_found_after_transcription_still_saves_nothing() {
    let b = Bench::new();
    let (engine, moment) = start(&b, b.store());
    let id = record(&engine.store, &[&sentences(SENTENCES)]);
    let first = block_file(&engine.store, &id, 0);
    moment.at(JobState::IdentifyingSpeakers, move |_| {
        change_a_byte(&first)
    });
    engine.enqueue(&id).unwrap();

    let error = failure(&b, &engine, &id);
    assert_eq!(error.code, ErrorCode::AudioCorrupted);
    assert_eq!(windows_done(&b), SENTENCES);
    assert_no_transcript(&engine, &id);
}

#[test]
fn a_failed_second_attempt_keeps_the_first_transcript() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&sentences(5)]);
    engine.enqueue(&id).unwrap();
    succeed(&engine, &id);
    let before = texts(&engine, &id);

    change_a_byte(&block_file(&engine.store, &id, 2));
    let again = engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
    let job = engine.store.job(&again.id).unwrap();
    assert_eq!(job.error.unwrap().code, ErrorCode::AudioCorrupted);
    assert_eq!(texts(&engine, &id), before);
}

/// Audio on a drive of its own, which can be unplugged.
fn with_drive(b: &Bench) -> (Store, PathBuf, PathBuf) {
    let drive = b.dir.path().join("drive");
    std::fs::create_dir(&drive).unwrap();
    let store = b.store();
    store.set_audio_dir(Some(&drive)).unwrap();
    (store, drive, b.dir.path().join("unplugged"))
}

#[test]
fn a_drive_unplugged_during_a_job_can_be_reconnected() {
    for stage in [JobState::Transcribing, JobState::IdentifyingSpeakers] {
        let b = Bench::new();
        let (store, drive, away) = with_drive(&b);
        let (engine, moment) = start(&b, store);
        let id = record(&engine.store, &[&sentences(SENTENCES)]);
        let (from, to) = (drive.clone(), away.clone());
        moment.at(stage, move |_| std::fs::rename(from, to).unwrap());
        let job = engine.enqueue(&id).unwrap();

        let error = failure(&b, &engine, &id);
        assert_eq!(error.code, ErrorCode::StorageUnavailable, "{stage:?}");
        assert!(error.action.is_some());
        assert_no_transcript(&engine, &id);

        engine.retry(&job.id).unwrap();
        let error = failure(&b, &engine, &id);
        assert_eq!(error.code, ErrorCode::StorageUnavailable, "{stage:?}");

        std::fs::rename(&away, &drive).unwrap();
        engine.retry(&job.id).unwrap();
        succeed(&engine, &id);
        assert_eq!(texts(&engine, &id).len(), SENTENCES);
        assert_eq!(windows_done(&b), SENTENCES, "{stage:?}");
    }
}

#[test]
fn transcribing_again_without_the_drive_asks_for_the_drive() {
    let b = Bench::new();
    let (store, drive, away) = with_drive(&b);
    let engine = b.start(store);
    let id = record(&engine.store, &[&sentences(2)]);
    std::fs::rename(&drive, &away).unwrap();
    let error = engine.enqueue(&id).unwrap_err();
    // The audio still exists, so it must not be reported as deleted.
    assert_eq!(error.code, ErrorCode::StorageUnavailable, "{error:?}");
}

#[test]
fn a_job_can_be_cancelled_in_every_stage_and_tried_again() {
    for stage in STAGES {
        let b = Bench::new();
        let (engine, moment) = start(&b, b.store());
        let canceller = engine.clone();
        moment.at(stage, move |job| canceller.cancel(&job.id).unwrap());
        // An import, so that preparing has work to stop.
        let source = b.wav("call.wav", &sentences(8));
        let m = engine.import(&source, Some("en".into()), false).unwrap();

        let m = wait_for(&engine, &m.id, finished);
        assert_eq!(m.status, MeetingStatus::Cancelled, "{stage:?}");
        let job = only_job(&engine);
        assert_eq!(job.state, JobState::Cancelled);
        assert!(job.error.is_none());
        assert!(texts(&engine, &m.id).is_empty());

        engine.retry(&job.id).unwrap();
        succeed(&engine, &m.id);
        assert_eq!(texts(&engine, &m.id).len(), 8, "{stage:?}");
        assert_eq!(windows_done(&b), 8, "{stage:?}");
    }
}

#[test]
fn quitting_in_any_stage_resumes_without_repeating_or_losing_speech() {
    for stage in STAGES {
        let b = Bench::new();
        let (engine, moment) = start(&b, b.store());
        let (quit, quitting) = channel();
        let quitter = engine.clone();
        moment.at(stage, move |_| {
            quit.send(std::thread::spawn(move || quitter.shutdown()))
                .unwrap();
            // Work goes on only once the shutdown has begun.
            std::thread::sleep(Duration::from_millis(200));
        });
        let source = b.wav("call.wav", &sentences(8));
        let m = engine.import(&source, Some("en".into()), false).unwrap();
        let shutdown = quitting.recv_timeout(Duration::from_secs(20)).unwrap();
        shutdown.join().unwrap();
        assert!(only_job(&engine).state != JobState::Completed, "{stage:?}");
        assert!(texts(&engine, &m.id).is_empty());
        drop((engine, moment));

        let engine = b.start(b.store());
        succeed(&engine, &m.id);
        assert_eq!(texts(&engine, &m.id).len(), 8, "{stage:?}");
        assert_eq!(windows_done(&b), 8, "{stage:?}");
    }
}

/// A job that gives way to a dictation again and again must get further each
/// time, so what takes long is not done twice.
#[test]
fn a_job_that_begins_again_does_not_look_for_speech_or_speakers_again() {
    let done = |b: &Bench| {
        let count = |n: &std::sync::atomic::AtomicUsize| n.load(Ordering::SeqCst);
        (count(&b.fakes.detected), count(&b.fakes.diarized))
    };
    // Undisturbed, for what one run takes.
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&sentences(8)]);
    engine.enqueue(&id).unwrap();
    succeed(&engine, &id);
    let once = done(&b);
    let voices = b.fakes.embedded.load(Ordering::SeqCst);
    assert!(once.0 > 0 && once.1 > 0 && voices > 2);

    // Stopped when everything but the last step is done.
    let b = Bench::new();
    let (engine, moment) = start(&b, b.store());
    let canceller = engine.clone();
    moment.at(JobState::Aligning, move |job| {
        canceller.cancel(&job.id).unwrap()
    });
    let id = record(&engine.store, &[&sentences(8)]);
    engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Cancelled);
    engine.retry(&only_job(&engine).id).unwrap();
    succeed(&engine, &id);
    assert_eq!(done(&b), once);
    assert_eq!(texts(&engine, &id).len(), 8);

    // Stopped in the middle of a stretch, after the speakers were told apart
    // and while the voice of the last sentence is taken. Each voice takes
    // long enough for what there is to be saved in between.
    let b = Bench::new();
    b.fakes.embed_ms.store(900, Ordering::SeqCst);
    *b.fakes.embed_fails_at.lock().unwrap() = Some(voices - 1);
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&sentences(8)]);
    engine.enqueue(&id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Failed);
    b.fakes.embed_ms.store(0, Ordering::SeqCst);
    engine.retry(&only_job(&engine).id).unwrap();
    succeed(&engine, &id);
    assert_eq!(done(&b), once, "who spoke when was known already");
    let again = b.fakes.embedded.load(Ordering::SeqCst) - voices;
    assert!(
        (1..voices - 2).contains(&again),
        "{again} of {voices} again"
    );
    assert_eq!(texts(&engine, &id).len(), 8);
}

#[test]
fn the_rest_of_a_cut_word_is_still_there_after_quitting() {
    let b = Bench::new();
    // Told with the second sentence, for the end of the first.
    *b.fakes.rest_of_line.lock().unwrap() = Some("ing".into());
    b.fakes.rest_waits.store(1, Ordering::SeqCst);
    b.fakes.no_word_times.store(true, Ordering::SeqCst);
    let (engine, moment) = start(&b, b.store());
    let (quit, quitting) = channel();
    let quitter = engine.clone();
    moment.at(JobState::IdentifyingSpeakers, move |_| {
        quit.send(std::thread::spawn(move || quitter.shutdown()))
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
    });
    let source = b.wav("call.wav", &sentences(3));
    let m = engine.import(&source, Some("en".into()), false).unwrap();
    let shutdown = quitting.recv_timeout(Duration::from_secs(20)).unwrap();
    shutdown.join().unwrap();
    assert!(only_job(&engine).state != JobState::Completed);
    drop((engine, moment));

    let engine = b.start(b.store());
    succeed(&engine, &m.id);
    let texts = texts(&engine, &m.id);
    assert!(texts[0].ends_with("ing"), "{texts:?}");
}

/// Queues a meeting twice more while its job runs, with a second worker free.
fn queue_a_running_meeting_again() -> (Bench, Engine, String, MeetingStatus) {
    let b = Bench::new();
    let store = b.store();
    let settings = Settings {
        max_concurrent_jobs: 2,
        ..Default::default()
    };
    store.save_settings(&settings).unwrap();
    let (engine, moment) = start(&b, store);
    let id = record(&engine.store, &[&sentences(6)]);
    let (tell, status) = channel();
    let (again, meeting) = (engine.clone(), id.clone());
    moment.at(JobState::Transcribing, move |job| {
        assert_eq!(again.enqueue(&meeting).unwrap().id, job.id);
        assert_eq!(again.enqueue(&meeting).unwrap().id, job.id);
        let refused = again.retry(&job.id).unwrap_err();
        assert_eq!(refused.code, ErrorCode::InvalidState);
        tell.send(again.store.meeting(&meeting).unwrap().status)
            .unwrap();
    });
    engine.enqueue(&id).unwrap();
    let status = status.recv_timeout(Duration::from_secs(20)).unwrap();
    (b, engine, id, status)
}

#[test]
fn queueing_a_running_meeting_again_does_not_process_it_twice() {
    let (b, engine, id, _) = queue_a_running_meeting_again();
    succeed(&engine, &id);
    assert_eq!(only_job(&engine).attempt, 1);
    assert_eq!(windows_done(&b), 6);
    assert_eq!(texts(&engine, &id).len(), 6);
}

#[test]
fn queueing_a_running_meeting_again_does_not_show_it_as_waiting() {
    let (_b, engine, id, status) = queue_a_running_meeting_again();
    succeed(&engine, &id);
    assert_eq!(status, MeetingStatus::Processing);
}

#[test]
fn a_retry_is_refused_once_the_audio_key_is_destroyed() {
    let b = Bench::new();
    *b.fakes.crash_after.lock().unwrap() = Some(2);
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&sentences(5)]);
    let job = engine.enqueue(&id).unwrap();
    assert_eq!(failure(&b, &engine, &id).code, ErrorCode::WorkerCrashed);

    engine.store.dispose_audio(&id).unwrap();
    let done = windows_done(&b);
    assert!(!only_job(&engine).can_retry);
    for refused in [
        engine.retry(&job.id).unwrap_err(),
        engine.enqueue(&id).unwrap_err(),
    ] {
        assert_eq!(refused.code, ErrorCode::AudioDisposed);
        assert_private(&b, &refused.message);
    }
    assert_eq!(only_job(&engine).state, JobState::Failed);
    assert_eq!(windows_done(&b), done);
}

#[test]
fn a_key_destroyed_during_a_job_stops_it() {
    let b = Bench::new();
    let (engine, moment) = start(&b, b.store());
    let id = record(&engine.store, &[&sentences(SENTENCES)]);
    let (store, meeting) = (engine.store.clone(), id.clone());
    moment.at(JobState::IdentifyingSpeakers, move |_| {
        store.dispose_audio(&meeting).unwrap()
    });
    engine.enqueue(&id).unwrap();
    assert_eq!(failure(&b, &engine, &id).code, ErrorCode::AudioDisposed);
    assert!(!only_job(&engine).can_retry);
    assert_no_transcript(&engine, &id);
}

#[test]
fn errors_never_repeat_a_file_or_what_was_said() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let path = b.dir.path().join(format!("{TITLE}.wav"));
    std::fs::write(&path, format!("{PARTICIPANT}: voice0 speaks.")).unwrap();
    let m = engine.import(&path, None, false).unwrap();
    failure(&b, &engine, &m.id);
    engine.delete_meeting(&m.id).unwrap();

    // A fault in a model adapter can carry the text it was working on.
    let spoken = format!("{PARTICIPANT} said voice0 speaks. {}", path.display());
    *b.fakes.speech_panic.lock().unwrap() = Some(spoken);
    let id = record(&engine.store, &[&sentences(2)]);
    let job = engine.enqueue(&id).unwrap();
    assert_eq!(failure(&b, &engine, &id).code, ErrorCode::Internal);

    *b.fakes.speech_panic.lock().unwrap() = None;
    engine.retry(&job.id).unwrap();
    succeed(&engine, &id);
    for notice in b.notices.lock().unwrap().iter() {
        assert_private(&b, notice);
    }
}

#[test]
fn repeated_speaker_failures_never_cost_the_finished_transcription() {
    let b = Bench::new();
    let crash = AppError::new(
        ErrorCode::WorkerCrashed,
        "The speaker model stopped unexpectedly.",
    );
    *b.fakes.speaker_error.lock().unwrap() = Some(crash);
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&sentences(7)]);
    let job = engine.enqueue(&id).unwrap();
    for attempt in 1..=3 {
        assert_eq!(failure(&b, &engine, &id).code, ErrorCode::WorkerCrashed);
        assert_eq!(only_job(&engine).attempt, attempt);
        assert_eq!(windows_done(&b), 7, "attempt {attempt}");
        assert_no_transcript(&engine, &id);
        if attempt == 3 {
            *b.fakes.speaker_error.lock().unwrap() = None;
        }
        engine.retry(&job.id).unwrap();
    }
    succeed(&engine, &id);
    assert_eq!(windows_done(&b), 7);
    assert_eq!(texts(&engine, &id).len(), 7);
}

/// Ann sits at the first microphone and Bob at the second. Each is also heard,
/// quieter and 100 ms late, by the other one. Bob talks more than Ann.
fn meeting_with_leakage() -> (Bench, Transcript) {
    let turns = [(ANN, 4_000), (BOB, 3_000), (ANN, 2_500), (BOB, 5_000)];
    let (mut first, mut second) = (vec![(500, 0)], vec![(500, 0)]);
    for (who, ms) in turns.into_iter().cycle().take(20) {
        // Loudness is the voice, so a leaked voice stays on its own side of
        // the fakes' limit between the two.
        let (here, there, leaked) = if who == ANN {
            (&mut first, &mut second, 9_500)
        } else {
            (&mut second, &mut first, 2_000)
        };
        here.extend([(ms, who), (2_000, 0)]);
        there.extend([(100, 0), (ms, leaked), (1_900, 0)]);
    }
    let b = Bench::new();
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&first, &second]);
    engine.enqueue(&id).unwrap();
    succeed(&engine, &id);
    let t = engine.store.transcript(&id).unwrap();
    (b, t)
}

#[test]
fn speech_heard_by_two_microphones_is_written_once() {
    let (_b, t) = meeting_with_leakage();
    let said: Vec<_> = t
        .segments
        .iter()
        .map(|s| (s.track_index, s.text.as_str()))
        .collect();
    let turns = [(0, "voice0 speaks."), (1, "voice1 speaks.")];
    let expected: Vec<_> = turns.into_iter().cycle().take(20).collect();
    assert_eq!(said, expected);
    assert_eq!(t.speakers.len(), 2);
}

#[test]
fn a_named_microphone_never_gives_its_name_to_a_voice_leaking_into_it() {
    let (_b, t) = meeting_with_leakage();
    let named = t.speakers.iter().find(|s| s.name == PARTICIPANT).unwrap();
    for s in &t.segments {
        let ann = s.text.contains("voice0");
        assert_eq!(s.speaker_id.as_ref() == Some(&named.id), ann, "{s:?}");
    }
}

/// Ann is at the Mac. Bob is on a call, heard only in what the Mac plays.
#[test]
fn a_call_has_two_people_even_without_a_speaker_model() {
    let b = Bench::new();
    b.fakes.no_speaker_model.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let new = NewMeeting {
        title: TITLE.into(),
        origin: MeetingOrigin::Recorded,
        source_name: None,
        language: Some("en".into()),
        expected_speakers: None,
    };
    let track = |label: &str| NewTrack {
        label: label.into(),
        participant: None,
    };
    let (mut ann, mut bob) = (vec![(500, 0)], vec![(500, 0)]);
    for _ in 0..4 {
        ann.extend([(3_000, ANN), (7_000, 0)]);
        bob.extend([(5_000, 0), (3_000, BOB), (2_000, 0)]);
    }
    let labels = [track("Microphone"), track(COMPUTER_SOUND_NAME)];
    let id = record_on(&engine.store, new, &labels, &[&ann, &bob]);
    engine.enqueue(&id).unwrap();
    succeed(&engine, &id);
    let t = engine.store.transcript(&id).unwrap();
    assert_eq!((t.segments.len(), t.speakers.len()), (8, 2));
    for pair in t.segments.windows(2) {
        assert!(pair[0].speaker_id.is_some());
        assert_ne!(pair[0].speaker_id, pair[1].speaker_id, "{pair:?}");
    }
}

#[test]
fn changing_the_speech_model_between_attempts_does_not_mix_their_text() {
    let b = Bench::new();
    b.fakes.sign_text.store(true, Ordering::SeqCst);
    *b.fakes.crash_after.lock().unwrap() = Some(4);
    let store = b.store();
    let choose = |store: &Store, model: &str| {
        let settings = Settings {
            speech_model: model.into(),
            ..store.settings().unwrap()
        };
        store.save_settings(&settings).unwrap();
    };
    choose(&store, "first-model");
    let engine = b.start(store);
    let id = record(&engine.store, &[&sentences(9)]);
    let job = engine.enqueue(&id).unwrap();
    failure(&b, &engine, &id);

    choose(&engine.store, "second-model");
    *b.fakes.crash_after.lock().unwrap() = None;
    engine.retry(&job.id).unwrap();
    succeed(&engine, &id);
    assert_eq!(texts(&engine, &id), vec!["voice0 second-model."; 9]);
    let m = engine.store.meeting(&id).unwrap();
    assert_eq!(m.speech_model.as_deref(), Some("second-model"));
}

#[test]
fn words_that_were_heard_live_become_the_transcript() {
    let b = Bench::new();
    let store = b.store();
    store
        .change_settings(|s| {
            s.online.connected = vec![OnlineApp::Codex];
            s.online.voice = Some(VoiceService::Codex);
        })
        .unwrap();
    // Two people, and a sentence that never reached the service.
    let id = record(
        &store,
        &[&[
            (3000, 20_000),
            (1000, 0),
            (3000, 5_000),
            (1000, 0),
            (3000, 20_000),
        ]],
    );
    let line = |start_ms, end_ms, text: &str| Kept {
        start_ms,
        end_ms,
        text: text.into(),
        computer: false,
    };
    let tamil = "ஹலோ, நான் இன்னைக்கு meeting பத்தி பேசுறேன்.";
    let english = "Okay, let us start.";
    let job = store.enqueue(&id).unwrap();
    kept::save(
        &store,
        &job.id,
        &[line(0, 3100, tamil), line(4000, 7100, english)],
    )
    .unwrap();

    let engine = b.start(store);
    succeed(&engine, &id);
    let t = engine.store.transcript(&id).unwrap();
    assert_eq!(
        texts(&engine, &id),
        [tamil, english, "voice0 speaks."],
        "word for word, and what was missed is added"
    );
    assert_eq!(t.segments[0].language.as_deref(), Some("ta"));
    assert_eq!(t.speakers.len(), 2);
    assert_eq!(t.segments[0].speaker_id, t.segments[2].speaker_id);
    assert_ne!(t.segments[0].speaker_id, t.segments[1].speaker_id);
    assert_eq!(t.meeting.speech_model.as_deref(), Some("online:codex"));
}

fn heard(id: u32, text: &str) -> LiveLine {
    LiveLine {
        id,
        start_ms: i64::from(id) * 1000,
        text: text.into(),
        settled: true,
        speaker: None,
    }
}

/// What the meeting page shows of the words heard while recording.
fn draft(engine: &Engine, id: &str) -> Vec<String> {
    let live = engine.live_transcript(id);
    live.map_or(vec![], |t| t.lines.into_iter().map(|l| l.text).collect())
}

fn wait_without_draft(engine: &Engine, id: &str) {
    wait_for(engine, id, |_| draft(engine, id).is_empty());
}

#[test]
fn words_heard_live_are_shown_until_the_transcript_replaces_them() {
    let b = Bench::new();
    let store = b.store();
    // Two recordings in a row: the second must not take the first one's words.
    let first = record(&store, &[&sentences(2)]);
    let second = record(&store, &[&sentences(3)]);
    store
        .save_live_words(&first, &[heard(8, "First meeting."), heard(16, "Goodbye.")])
        .unwrap();
    store
        .save_live_words(&second, &[heard(8, "Second meeting.")])
        .unwrap();
    store.enqueue(&first).unwrap();
    store.enqueue(&second).unwrap();
    // Before anything is transcribed, and after the app was opened again.
    let engine = b.start(store);
    succeed_both(&engine, &[&first, &second]);
    for (id, passages) in [(&first, 2), (&second, 3)] {
        wait_without_draft(&engine, id);
        assert_eq!(texts(&engine, id).len(), passages, "written once");
        assert!(engine.store.live_words(id).unwrap().is_empty());
    }
}

fn succeed_both(engine: &Engine, ids: &[&String]) {
    for id in ids {
        let m = wait_for(engine, id, finished);
        assert_eq!(m.status, MeetingStatus::Ready);
    }
}

#[test]
fn the_words_of_two_recordings_wait_side_by_side_also_after_a_restart() {
    let b = Bench::new();
    let store = b.store();
    let first = record(&store, &[&sentences(2)]);
    let second = record(&store, &[&sentences(2)]);
    store
        .save_live_words(&first, &[heard(8, "First meeting.")])
        .unwrap();
    store
        .save_live_words(&second, &[heard(8, "Second meeting.")])
        .unwrap();
    // Their transcription was given up, so nothing replaces them.
    for id in [&first, &second] {
        store
            .set_meeting_status(id, MeetingStatus::Cancelled)
            .unwrap();
    }
    drop(store);
    let engine = b.start(b.store());
    assert_eq!(draft(&engine, &first), ["First meeting."]);
    assert_eq!(draft(&engine, &second), ["Second meeting."]);
    assert!(draft(&engine, "no such meeting").is_empty());
    engine.shutdown();
    drop(engine);
    let engine = b.start(b.store());
    assert_eq!(draft(&engine, &first), ["First meeting."]);
    assert_eq!(draft(&engine, &second), ["Second meeting."]);
}

#[test]
fn words_heard_live_stay_when_the_transcription_fails_or_is_cancelled() {
    let b = Bench::new();
    let crash = AppError::new(
        ErrorCode::WorkerCrashed,
        "The speaker model stopped unexpectedly.",
    );
    *b.fakes.speaker_error.lock().unwrap() = Some(crash);
    let (engine, moment) = start(&b, b.store());
    let id = record(&engine.store, &[&sentences(3)]);
    let words = [heard(8, "We agreed on the budget."), heard(16, "Thanks.")];
    engine.store.save_live_words(&id, &words).unwrap();
    let job = engine.enqueue(&id).unwrap();
    assert_eq!(failure(&b, &engine, &id).code, ErrorCode::WorkerCrashed);
    assert_no_transcript(&engine, &id);
    assert_eq!(draft(&engine, &id), ["We agreed on the budget.", "Thanks."]);

    // Tried again and cancelled half way.
    let canceller = engine.clone();
    moment.at(JobState::Transcribing, move |job| {
        canceller.cancel(&job.id).unwrap()
    });
    engine.retry(&job.id).unwrap();
    let m = wait_for(&engine, &id, finished);
    assert_eq!(m.status, MeetingStatus::Cancelled);
    assert_eq!(draft(&engine, &id).len(), 2);

    // And once it works, the transcript stands in their place.
    *b.fakes.speaker_error.lock().unwrap() = None;
    engine.retry(&job.id).unwrap();
    succeed(&engine, &id);
    wait_without_draft(&engine, &id);
    assert_eq!(texts(&engine, &id).len(), 3);
}

#[test]
fn a_speaker_model_that_goes_missing_half_way_still_leaves_the_words() {
    let b = Bench::new();
    // It was found when the job looked for it, and is gone when it is loaded.
    let gone = AppError::new(
        ErrorCode::ModelMissing,
        "Speaker separation is not installed",
    )
    .with_action("Download or import it in AI Models");
    *b.fakes.speaker_error.lock().unwrap() = Some(gone);
    let engine = b.start(b.store());
    let id = record(&engine.store, &[&sentences(4)]);
    engine.enqueue(&id).unwrap();
    succeed(&engine, &id);
    let t = engine.store.transcript(&id).unwrap();
    assert_eq!(t.segments.len(), 4);
    assert_eq!(t.meeting.speaker_model, None, "it says who made it");
    assert!(t.meeting.speech_model.is_some());
    assert!(only_job(&engine).error.is_none());
}
