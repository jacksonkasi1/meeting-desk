mod support;

use md_types::*;
use std::sync::atomic::Ordering;
use support::*;

const ANN: i16 = 20_000;
const BOB: i16 = 5_000;

fn conversation() -> Vec<(u32, i16)> {
    vec![
        (500, 0),
        (4000, ANN),
        (800, 0),
        (3000, BOB),
        (700, 0),
        (2000, ANN),
        (500, 0),
    ]
}

#[test]
fn import_to_reviewed_transcript_then_audio_is_destroyed() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let source = b.wav("board call.wav", &conversation());
    let original = std::fs::read(&source).unwrap();

    let m = engine.import(&source, Some("en".into()), false).unwrap();
    assert_eq!(m.title, "board call");
    let m = wait_for(&engine, &m.id, finished);
    assert_eq!(m.status, MeetingStatus::Ready);
    assert!((m.duration_ms - 11_500).abs() < 100, "{}", m.duration_ms);

    let t = engine.store.transcript(&m.id).unwrap();
    let said: Vec<_> = t
        .segments
        .iter()
        .map(|s| {
            let who = t
                .speakers
                .iter()
                .find(|p| Some(&p.id) == s.speaker_id.as_ref());
            (who.map(|p| p.name.as_str()), s.text.as_str(), s.start_ms)
        })
        .collect();
    assert_eq!(said.len(), 3, "{said:?}");
    assert_eq!(
        (said[0].0, said[1].0, said[2].0),
        (Some("Speaker 1"), Some("Speaker 2"), Some("Speaker 1"))
    );
    assert!((said[1].2 - 5300).abs() < 150, "{said:?}");
    assert!(!b.fakes.loaded_together.load(Ordering::SeqCst));

    let mut passage = engine.passage_sound(&t.segments[0].id).unwrap();
    let mut heard = vec![0; 1_600];
    let from = (t.segments[0].start_ms * 16) as usize + 4_000;
    assert_eq!(
        passage.sound.read(from, &mut heard),
        md_engine::sound::Read::Whole
    );
    assert!(heard.iter().any(|s| *s != 0));
    drop(passage);
    engine
        .store
        .rename_speaker(&t.speakers[0].id, "Asha")
        .unwrap();
    let m = engine.finish_review(&m.id).unwrap();
    assert_eq!(
        (m.status, m.audio_state),
        (MeetingStatus::Completed, AudioState::Disposed)
    );

    assert_eq!(
        engine.passage_sound(&t.segments[0].id).err().unwrap().code,
        ErrorCode::AudioDisposed
    );
    assert_eq!(
        engine.enqueue(&m.id).unwrap_err().code,
        ErrorCode::AudioDisposed
    );

    // Reopen from disk: the transcript survives, the audio does not.
    engine.shutdown();
    drop(engine);
    let store = b.store();
    let t = store.transcript(&m.id).unwrap();
    assert_eq!(t.speakers[0].name, "Asha");
    assert_eq!(t.segments.len(), 3);
    assert_eq!(
        store.read_block(&m.id, 0, 0).unwrap_err().code,
        ErrorCode::AudioDisposed
    );
    assert_eq!(
        std::fs::read(&source).unwrap(),
        original,
        "the imported file must not change"
    );
}

#[test]
fn retry_after_a_crash_reuses_finished_work() {
    let b = Bench::new();
    let engine = b.start(b.store());
    // Long silences force one window per sentence.
    let parts: Vec<_> = (0..8).flat_map(|_| [(2000, ANN), (3000, 0)]).collect();
    *b.fakes.crash_after.lock().unwrap() = Some(5);
    let m = engine.import(&b.wav("a.wav", &parts), None, false).unwrap();
    let m = wait_for(&engine, &m.id, finished);
    assert_eq!(m.status, MeetingStatus::Failed);
    let job = engine.store.jobs().unwrap().remove(0);
    assert_eq!(job.error.as_ref().unwrap().code, ErrorCode::WorkerCrashed);
    assert!(job.can_retry);

    *b.fakes.crash_after.lock().unwrap() = None;
    engine.retry(&job.id).unwrap();
    assert_eq!(
        wait_for(&engine, &m.id, finished).status,
        MeetingStatus::Ready
    );
    // Five saved windows, one failure, three remaining.
    assert_eq!(b.fakes.transcribed.load(Ordering::SeqCst), 9);
    let words: usize = engine
        .store
        .transcript(&m.id)
        .unwrap()
        .segments
        .iter()
        .map(|s| s.text.split(' ').count())
        .sum();
    assert_eq!(words, 16);
}

#[test]
fn quitting_mid_job_resumes_at_next_launch() {
    let b = Bench::new();
    b.fakes.slow.store(true, Ordering::SeqCst);
    let parts: Vec<_> = (0..30).flat_map(|_| [(1000, BOB), (2500, 0)]).collect();
    let engine = b.start(b.store());
    let m = engine.import(&b.wav("a.wav", &parts), None, false).unwrap();
    while b.fakes.transcribed.load(Ordering::SeqCst) < 5 {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    engine.shutdown();
    let before = b.fakes.transcribed.load(Ordering::SeqCst);
    assert!(before < 30);
    drop(engine);

    let engine = b.start(b.store());
    assert_eq!(
        wait_for(&engine, &m.id, finished).status,
        MeetingStatus::Ready
    );
    assert!(b.fakes.transcribed.load(Ordering::SeqCst) <= 31);
}

#[test]
fn cancel_keeps_an_earlier_transcript() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let parts: Vec<_> = (0..20).flat_map(|_| [(1000, ANN), (2500, 0)]).collect();
    let m = engine.import(&b.wav("a.wav", &parts), None, false).unwrap();
    wait_for(&engine, &m.id, finished);
    let segments = engine.store.transcript(&m.id).unwrap().segments.len();

    b.fakes.slow.store(true, Ordering::SeqCst);
    let job = engine.enqueue(&m.id).unwrap();
    wait_for(&engine, &m.id, |m| m.status == MeetingStatus::Processing);
    engine.cancel(&job.id).unwrap();
    assert_eq!(
        wait_for(&engine, &m.id, finished).status,
        MeetingStatus::Ready
    );
    assert_eq!(
        engine.store.job(&job.id).unwrap().state,
        JobState::Cancelled
    );
    assert_eq!(
        engine.store.transcript(&m.id).unwrap().segments.len(),
        segments
    );
}

#[test]
fn automatic_disposal_after_transcription() {
    let b = Bench::new();
    let store = b.store();
    let settings = Settings {
        retention: RetentionPolicy::AfterTranscription,
        ..Default::default()
    };
    store.save_settings(&settings).unwrap();
    let engine = b.start(store);
    let m = engine
        .import(&b.wav("a.wav", &conversation()), None, false)
        .unwrap();
    let m = wait_for(&engine, &m.id, |m| {
        finished(m) && m.audio_state == AudioState::Disposed
    });
    assert_eq!(m.audio_state, AudioState::Disposed);
    assert_eq!(engine.store.transcript(&m.id).unwrap().segments.len(), 3);
}

#[test]
fn speaker_who_returns_after_forty_minutes_keeps_the_label_in_bounded_memory() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let mut parts = vec![(3000, ANN), (2500, 0), (3000, BOB)];
    parts.extend((0..40).flat_map(|_| [(55_000, 0), (5_000, BOB)]));
    parts.extend([(2500, 0), (3000, ANN)]);
    let m = engine
        .import(&b.wav("long.wav", &parts), None, false)
        .unwrap();
    wait_for(&engine, &m.id, finished);
    let t = engine.store.transcript(&m.id).unwrap();
    assert_eq!(t.speakers.len(), 2);
    assert_eq!(
        t.segments.first().unwrap().speaker_id,
        t.segments.last().unwrap().speaker_id
    );
    let minutes = b.fakes.largest_input.load(Ordering::SeqCst) / 16_000 / 60;
    assert!(minutes <= 11, "a model was given {minutes} minutes at once");
}

#[test]
fn unusable_files_fail_with_an_explanation() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let path = b.dir.path().join("notes.wav");
    std::fs::write(&path, b"not audio").unwrap();
    let m = engine.import(&path, None, false).unwrap();
    assert_eq!(
        wait_for(&engine, &m.id, finished).status,
        MeetingStatus::Failed
    );
    let error = engine.store.jobs().unwrap().remove(0).error.unwrap();
    assert!(!error.message.is_empty());
    assert!(!error.message.contains(path.to_str().unwrap()));
    assert_eq!(
        engine
            .import(&b.dir.path().join("none.wav"), None, false)
            .unwrap_err()
            .code,
        ErrorCode::NotFound
    );
}

#[test]
fn deleting_a_meeting_stops_its_job() {
    let b = Bench::new();
    b.fakes.slow.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let parts: Vec<_> = (0..30).flat_map(|_| [(1000, BOB), (2500, 0)]).collect();
    let m = engine.import(&b.wav("a.wav", &parts), None, false).unwrap();
    wait_for(&engine, &m.id, |m| m.status == MeetingStatus::Processing);
    engine.delete_meeting(&m.id).unwrap();
    assert!(engine.store.meeting(&m.id).is_err());
    assert!(engine.store.jobs().unwrap().is_empty());
}

#[test]
fn each_language_is_kept_as_spoken() {
    let b = Bench::new();
    b.fakes.bilingual.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let m = engine
        .import(&b.wav("mixed.wav", &conversation()), None, false)
        .unwrap();
    wait_for(&engine, &m.id, finished);
    let t = engine.store.transcript(&m.id).unwrap();
    let languages: Vec<_> = t
        .segments
        .iter()
        .map(|s| s.language.as_deref().unwrap_or(""))
        .collect();
    assert_eq!(languages, ["en", "hi", "en"]);
}

#[test]
fn a_sentence_in_two_languages_takes_one_heard_nearby() {
    let b = Bench::new();
    b.fakes.bilingual.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let parts = [
        (3000, BOB),
        (1000, 0),
        (3000, ANN),
        (1000, 0),
        (3000, MIXED_SPEECH as i16),
    ];
    let m = engine
        .import(&b.wav("mixed.wav", &parts), None, false)
        .unwrap();
    wait_for(&engine, &m.id, finished);
    let t = engine.store.transcript(&m.id).unwrap();
    let languages: Vec<_> = t
        .segments
        .iter()
        .filter_map(|s| s.language.as_deref())
        .collect();
    assert_eq!(languages, ["hi", "en", "hi"]);
}

#[test]
fn a_reply_given_to_the_wrong_speaker_is_corrected_by_voice() {
    let b = Bench::new();
    *b.fakes.misheard_turn.lock().unwrap() = Some(3);
    let engine = b.start(b.store());
    let mut parts = conversation();
    parts.extend([(6000, BOB), (500, 0), (6000, ANN)]);
    let m = engine
        .import(&b.wav("quick.wav", &parts), None, false)
        .unwrap();
    wait_for(&engine, &m.id, finished);
    let t = engine.store.transcript(&m.id).unwrap();
    assert_eq!(t.speakers.len(), 2);
    for s in &t.segments {
        let loud = s.text.contains("voice0");
        assert_eq!(
            s.speaker_id.as_ref() == Some(&t.speakers[0].id),
            loud,
            "{s:?}"
        );
    }
}

#[test]
fn a_language_the_model_does_not_know_is_refused() {
    let b = Bench::new();
    *b.fakes.languages.lock().unwrap() = vec!["en".into()];
    let engine = b.start(b.store());
    let source = b.wav("tamil.wav", &conversation());
    let m = engine.import(&source, Some("ta".into()), false).unwrap();
    let m = wait_for(&engine, &m.id, |m| m.status == MeetingStatus::Failed);
    let job = engine.store.jobs().unwrap().remove(0);
    assert_eq!(job.meeting_id, m.id);
    assert_eq!(job.error.unwrap().code, ErrorCode::InvalidInput);
}

#[test]
fn a_meeting_is_written_down_without_a_speaker_model() {
    let b = Bench::new();
    b.fakes.no_speaker_model.store(true, Ordering::SeqCst);
    let engine = b.start(b.store());
    let source = b.wav("call.wav", &conversation());
    let m = engine.import(&source, Some("en".into()), false).unwrap();
    let m = wait_for(&engine, &m.id, finished);
    assert_eq!(m.status, MeetingStatus::Ready, "nothing needs checking");
    assert!(m.speech_model.is_some());
    assert_eq!(m.speaker_model, None);
    let t = engine.store.transcript(&m.id).unwrap();
    assert!(t.speakers.is_empty());
    assert!(!t.segments.is_empty());
    assert!(t.segments.iter().all(|s| s.speaker_id.is_none()));

    // Installed later, the same audio can be done again with speakers.
    b.fakes.no_speaker_model.store(false, Ordering::SeqCst);
    engine.enqueue(&m.id).unwrap();
    let m = wait_for(&engine, &m.id, |m| m.speaker_model.is_some());
    assert_eq!(engine.store.transcript(&m.id).unwrap().speakers.len(), 2);
}

#[test]
fn new_transcripts_use_the_dictionary_and_old_ones_stay() {
    let b = Bench::new();
    let engine = b.start(b.store());
    let source = b.wav("call.wav", &conversation());
    let words = |id: &str| {
        let t = engine.store.transcript(id).unwrap();
        t.segments.into_iter().map(|s| s.text).collect::<Vec<_>>()
    };
    let old = engine.import(&source, Some("en".into()), false).unwrap();
    wait_for(&engine, &old.id, finished);
    let before = words(&old.id);

    let mut settings = engine.store.settings().unwrap();
    settings.dictionary = vec![DictionaryWord {
        heard: "voice0 speaks".into(),
        write: "Asha Speaks".into(),
    }];
    engine.store.save_settings(&settings).unwrap();
    let new = engine.import(&source, Some("en".into()), false).unwrap();
    wait_for(&engine, &new.id, finished);
    assert_eq!(
        words(&new.id),
        ["Asha Speaks.", "voice1 speaks.", "Asha Speaks."]
    );
    assert_eq!(words(&old.id), before);
}
