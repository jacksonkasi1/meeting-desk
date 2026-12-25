//! The index for searching by meaning, with vectors a test makes up.

mod common;

use common::*;
use md_store::*;
use md_types::*;
use std::time::{Duration, Instant};

const MODEL: &str = "embeddinggemma-300m";
const AT_ONCE: Duration = Duration::ZERO;

/// What a word is about: the same direction for the same thing.
fn vector(text: &str) -> Vec<f32> {
    let mut out = vec![0.0; MEANING_SIZE];
    out[MEANING_SIZE - 1] = 0.1;
    for (i, about) in [
        ["price", "cost"],
        ["travel", "trip"],
        ["hiring", "candidate"],
    ]
    .iter()
    .enumerate()
    {
        let text = text.to_lowercase();
        out[i] = about.iter().map(|w| text.matches(w).count()).sum::<usize>() as f32;
    }
    let length = out.iter().map(|v| v * v).sum::<f32>().sqrt();
    out.iter().map(|v| v / length).collect()
}

fn read(f: &Fixture) -> usize {
    let mut texts = 0;
    while let Some(unread) = f.store.next_unread(MODEL, 8, AT_ONCE, &[]).unwrap() {
        texts += unread.texts.len();
        let vectors: Vec<_> = unread.texts.iter().map(|t| vector(t)).collect();
        assert!(f.store.save_meanings(&unread, &vectors).unwrap());
    }
    texts
}

fn talk(f: &Fixture, title: &str, said: &[&str]) -> String {
    let made = f
        .store
        .create_meeting(new_meeting(title), RecoveryPolicy::Recoverable, &[]);
    let id = made.unwrap().0.id;
    let said: Vec<_> = said
        .iter()
        .enumerate()
        .map(|(i, text)| segment(i as i64 * 2000, Some(i % 2), text))
        .collect();
    f.store
        .replace_transcript(&id, &speakers(2), &said, &UsedModels::default())
        .unwrap();
    f.store
        .set_meeting_status(&id, MeetingStatus::Ready)
        .unwrap();
    id
}

fn all(f: &Fixture) -> Vec<String> {
    let entries = f.store.meetings_in(&AssistantScope::All).unwrap();
    entries.into_iter().map(|e| e.meeting_id).collect()
}

/// Those that are really about it, not only the least far away.
fn near(f: &Fixture, question: &str, ids: &[String]) -> Vec<NearPiece> {
    let found = f
        .store
        .nearest_pieces(MODEL, &vector(question), ids, None, 50);
    let mut found = found.unwrap();
    found.retain(|p| p.score > 0.5);
    found
}

fn figures(f: &Fixture) -> (u32, u32) {
    let index = f.store.search_index(MODEL).unwrap();
    assert_eq!(
        index.bytes > 0,
        f.count("SELECT count(*) FROM meaning_vectors") > 0
    );
    (index.indexed, index.meetings)
}

#[test]
fn each_part_is_found_by_its_meaning_in_the_meetings_asked_about() {
    let f = Fixture::new();
    let a = talk(&f, "A", &["Good morning.", "The price is too high."]);
    let b = talk(&f, "B", &["We found a good candidate."]);
    let doc = document(&[
        paragraph("Hello"),
        serde_json::json!({"type": "paragraph"}),
        paragraph("Trip in May"),
    ]);
    f.store.save_notes_document(&b, &doc).unwrap();
    f.meeting(1); // nothing in it
    assert_eq!(figures(&f), (0, 2));
    assert!(!f.store.has_meanings(MODEL, &all(&f)).unwrap());
    let first = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    assert_eq!(first.meeting_id, b, "newest first");
    assert_eq!(read(&f), 3);
    assert_eq!(figures(&f), (2, 2));

    let found = near(&f, "What does it cost?", &all(&f));
    assert_eq!(found.len(), 1);
    assert_eq!(
        (&found[0].meeting_id, found[0].part),
        (&a, MeetingPart::Transcript)
    );
    let segments = f.store.transcript(&a).unwrap().segments;
    let ids: Vec<_> = segments.into_iter().map(|s| s.id).collect();
    assert_eq!(found[0].passages, ids);
    assert!(near(&f, "What does it cost?", std::slice::from_ref(&b)).is_empty());

    let found = near(&f, "travel", &all(&f));
    assert_eq!(
        (found[0].part, found[0].passages.join(" ")),
        (MeetingPart::Notes, "0 2".into())
    );
    let notes = |part| {
        let q = vector("candidate");
        let found = f.store.nearest_pieces(MODEL, &q, &all(&f), Some(part), 50);
        found
            .unwrap()
            .into_iter()
            .map(|p| p.part)
            .collect::<Vec<_>>()
    };
    assert_eq!(notes(MeetingPart::Notes), [MeetingPart::Notes]);
    assert!(notes(MeetingPart::Summary).is_empty());
    // Vectors of another model cannot be compared.
    let other = f
        .store
        .nearest_pieces("other", &vector("trip"), &all(&f), None, 9);
    assert!(other.unwrap().is_empty());
    assert_eq!(f.store.search_index("other").unwrap().indexed, 0);
}

#[test]
fn only_what_changed_is_read_again() {
    let f = Fixture::new();
    let long = "Nothing that matters here. ".repeat(50);
    let id = talk(&f, "A", &[&long, &long, &long, "The price is high."]);
    assert_eq!(read(&f), 3);
    assert_eq!(read(&f), 0);
    let last = f.store.transcript(&id).unwrap().segments[3].id.clone();

    f.store.edit_segment(&last, "The trip is long.").unwrap();
    assert_eq!(figures(&f), (0, 1));
    assert!(
        near(&f, "cost", &all(&f)).len() == 1,
        "until it is read again"
    );
    assert_eq!(read(&f), 1);
    assert!(near(&f, "cost", &all(&f)).is_empty());
    assert_eq!(near(&f, "travel", &all(&f)).len(), 1);
    f.store.undo(&id).unwrap();
    assert_eq!(read(&f), 1);
    assert_eq!(near(&f, "cost", &all(&f)).len(), 1);

    // A flag changes nothing that is searched.
    f.store.set_flag(&last, true).unwrap();
    assert_eq!(figures(&f), (1, 1));
    // The name of a speaker is part of what they said.
    let speakers = f.store.transcript(&id).unwrap().speakers;
    f.store.rename_speaker(&speakers[0].id, "Asha").unwrap();
    let unread = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    assert!(unread.texts[0].starts_with("Asha: "));
    read(&f);

    let doc = document(&[paragraph("The trip")]);
    f.store.save_notes_document(&id, &doc).unwrap();
    assert_eq!(read(&f), 1);
    // Saved again as it was, and then taken out.
    f.store.save_notes_document(&id, &doc).unwrap();
    assert_eq!(figures(&f), (0, 1));
    assert_eq!(read(&f), 0);
    assert_eq!(near(&f, "travel", &all(&f)).len(), 1);
    f.store.save_notes_document(&id, &document(&[])).unwrap();
    assert_eq!(read(&f), 0);
    assert!(near(&f, "travel", &all(&f)).is_empty());

    f.store
        .replace_transcript(
            &id,
            &[],
            &[segment(0, None, "Hiring")],
            &UsedModels::default(),
        )
        .unwrap();
    assert_eq!(read(&f), 1);
    assert_eq!(f.count("SELECT count(*) FROM meaning_vectors"), 1);
}

#[test]
fn a_summary_is_found_and_follows_its_changes() {
    let f = Fixture::new();
    let id = talk(&f, "Zenith", &["Yes."]);
    read(&f);
    f.store.queue_summary(&id, true).unwrap();
    assert_eq!(figures(&f), (1, 1), "nothing is written yet");
    let summary = Summary {
        overview: "About the price.".into(),
        key_points: vec![],
        decisions: vec![],
        actions: vec![],
        at_ms: 0,
        model: used("w"),
        outdated: false,
    };
    let words = f.store.transcript(&id).unwrap();
    f.store.save_summary(&words, &summary, None, true).unwrap();
    assert_eq!(read(&f), 1);
    let found = near(&f, "cost", &all(&f));
    assert_eq!(found[0].part, MeetingPart::Summary);
    assert!(found[0].passages.is_empty());
    f.store.rename_meeting(&id, "Trip").unwrap();
    let unread = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    assert_eq!(unread.texts, ["Trip\nAbout the price."]);
}

#[test]
fn nothing_is_kept_of_a_meeting_that_changed_or_went() {
    let f = Fixture::new();
    let id = talk(&f, "A", &["The price is high."]);
    let next = || {
        f.store
            .next_unread(MODEL, 8, AT_ONCE, &[])
            .unwrap()
            .unwrap()
    };
    let vectors = [vector("cost")];
    let unread = next();
    let segment = f.store.transcript(&id).unwrap().segments[0].id.clone();
    f.store.edit_segment(&segment, "Hello").unwrap();
    assert!(!f.store.save_meanings(&unread, &vectors).unwrap());
    let unread = next();
    assert!(f.store.save_meanings(&unread, &[]).is_err());
    assert!(f.store.save_meanings(&unread, &[vec![1.0]]).is_err());
    f.store.trash_meeting(&id).unwrap();
    assert!(!f.store.save_meanings(&unread, &vectors).unwrap());
    assert!(f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .is_none());
    f.store.restore_meeting(&id).unwrap();
    let unread = next();
    f.store.delete_meeting(&id).unwrap();
    assert!(!f.store.save_meanings(&unread, &vectors).unwrap());
    assert_eq!(f.count("SELECT count(*) FROM meaning_meetings"), 0);
    assert_eq!(f.count("SELECT count(*) FROM meaning_vectors"), 0);
}

#[test]
fn the_trash_is_not_searched_and_deleting_takes_the_vectors_along() {
    let f = Fixture::new();
    let id = talk(&f, "A", &["The price is high."]);
    read(&f);
    let ids = all(&f);
    f.store.trash_meeting(&id).unwrap();
    assert!(near(&f, "cost", &ids).is_empty());
    assert!(!f.store.has_meanings(MODEL, &ids).unwrap());
    assert_eq!(figures(&f), (0, 0));
    f.store.restore_meeting(&id).unwrap();
    assert_eq!(near(&f, "cost", &ids).len(), 1);
    assert_eq!(figures(&f), (1, 1));
    f.store.delete_meeting(&id).unwrap();
    assert_eq!(f.count("SELECT count(*) FROM meaning_vectors"), 0);
    assert_eq!(f.count("SELECT count(*) FROM meaning_pieces"), 0);
}

#[test]
fn a_person_who_is_still_writing_is_not_followed() {
    let f = Fixture::new();
    let old = talk(&f, "A", &["The price is high."]);
    let id = talk(&f, "B", &["The trip."]);
    let next = |quiet, except: &[String]| {
        let found = f.store.next_unread(MODEL, 8, quiet, except).unwrap();
        found.map(|u| u.meeting_id)
    };
    assert_eq!(next(Duration::from_secs(60), &[]), None);
    assert_eq!(next(AT_ONCE, &[]), Some(id.clone()));
    assert_eq!(next(AT_ONCE, &[id]), Some(old));
}

#[test]
fn a_long_meeting_is_read_in_parts_and_goes_on_after_a_restart() {
    let f = Fixture::new();
    let long = "The price again. ".repeat(80);
    talk(&f, "A", &[long.as_str(); 12]);
    let unread = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    assert_eq!(unread.texts.len(), 8);
    let vectors: Vec<_> = unread.texts.iter().map(|t| vector(t)).collect();
    f.store.save_meanings(&unread, &vectors).unwrap();
    assert_eq!(figures(&f), (0, 1));
    assert_eq!(near(&f, "cost", &all(&f)).len(), 8, "found already");
    let f = f.reopen();
    assert_eq!(read(&f), 4);
    assert_eq!(figures(&f), (1, 1));
}

#[test]
fn another_model_begins_anew() {
    let f = Fixture::new();
    talk(&f, "A", &["The price is high."]);
    read(&f);
    f.store
        .change_settings(|s| s.search_model = "other".into())
        .unwrap();
    let unread = f
        .store
        .next_unread("other", 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    assert_eq!(unread.texts.len(), 1);
    assert!(f.store.save_meanings(&unread, &[vector("trip")]).unwrap());
    assert!(near(&f, "cost", &all(&f)).is_empty());
    assert_eq!(f.store.search_index("other").unwrap().indexed, 1);
    assert_eq!(f.count("SELECT count(*) FROM meaning_vectors"), 1);
}

#[test]
fn a_cleaned_index_stays_empty_until_it_is_wanted_again() {
    let f = Fixture::new();
    talk(&f, "A", &["The price is high."]);
    talk(&f, "B", &["The trip."]);
    let unread = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    f.store.save_meanings(&unread, &[vector("trip")]).unwrap();
    let unread = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    f.store.clear_search_index().unwrap();
    assert!(!f.store.settings().unwrap().search_by_meaning);
    assert!(!f.store.save_meanings(&unread, &[vector("cost")]).unwrap());
    let index = f.store.search_index(MODEL).unwrap();
    assert_eq!((index.bytes, index.indexed, index.meetings), (0, 0, 2));
    f.store
        .change_settings(|s| s.search_by_meaning = true)
        .unwrap();
    assert_eq!(read(&f), 2);
}

/// Each vector as it would stand in the file if it were not encrypted.
#[test]
fn no_file_holds_a_vector() {
    let f = Fixture::new();
    talk(&f, "A", &["The price is high."]);
    let unread = f
        .store
        .next_unread(MODEL, 8, AT_ONCE, &[])
        .unwrap()
        .unwrap();
    let vector: Vec<f32> = (0..MEANING_SIZE)
        .map(|i| (i as f32 * 0.7).sin() / 11.3)
        .collect();
    assert!(f.store.save_meanings(&unread, &[vector]).unwrap());
    let sql = "SELECT vector FROM meaning_vectors";
    let kept: Vec<u8> = f.sql().query_row(sql, [], |r| r.get(0)).unwrap();
    assert_eq!(kept.len(), MEANING_SIZE + 4);
    let check = |dir: &std::path::Path| {
        for path in files_under(dir).into_iter().filter(|p| p.is_file()) {
            let bytes = std::fs::read(&path).unwrap();
            for part in kept[4..].as_chunks::<16>().0 {
                assert!(!bytes.windows(16).any(|w| w == part), "in {path:?}");
            }
        }
    };
    check(&f.data());
    let Fixture { dir, store, .. } = f;
    drop(store);
    check(&dir.path().join("data"));
}

/// About a thousand hours of meetings. To be run by hand, optimised:
/// `cargo test --release -p md-store --test meanings -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn how_long_a_search_takes() {
    let f = Fixture::new();
    for _ in 0..600 {
        f.meeting(0);
    }
    let mut state = 1u64;
    let mut next = || {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as u8
    };
    let mut db = f.sql();
    let tx = db.transaction().unwrap();
    let passages = serde_json::to_string(&vec!["x".repeat(36); 20]).unwrap();
    tx.execute("UPDATE meaning_meetings SET model = ?1, bytes = 1", [MODEL])
        .unwrap();
    for meeting in 1..=600 {
        for digest in 0..50 {
            let mut vector = 0.001f32.to_le_bytes().to_vec();
            vector.extend((0..MEANING_SIZE).map(|_| next()));
            tx.execute(
                "INSERT INTO meaning_vectors VALUES (?1, ?2, ?3)",
                (meeting, digest, vector),
            )
            .unwrap();
            tx.execute(
                "INSERT INTO meaning_pieces VALUES (?1, ?2, 'transcript', ?3)",
                (meeting, digest, &passages),
            )
            .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(db);
    let ids = all(&f);
    let question = vector("cost");
    for part in [
        None,
        None,
        None,
        Some(MeetingPart::Notes),
        Some(MeetingPart::Transcript),
    ] {
        let start = Instant::now();
        let found = f.store.nearest_pieces(MODEL, &question, &ids, part, 24);
        let took = start.elapsed();
        println!("{part:?}: {} of 30000 in {took:?}", found.unwrap().len());
    }
    let start = Instant::now();
    f.store.next_unread("other", 8, AT_ONCE, &ids).unwrap();
    println!("nothing unread: {:?}", start.elapsed());
    let start = Instant::now();
    f.store.search_index(MODEL).unwrap();
    println!("figures: {:?}", start.elapsed());
}
