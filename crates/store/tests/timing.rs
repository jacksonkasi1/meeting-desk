//! How long the calls behind the window take with a large library. Invented
//! data, no models. Run with:
//! `cargo test -p md-store --test timing -- --ignored --nocapture`

mod common;

use common::*;
use md_store::*;
use md_types::*;
use std::time::{Duration, Instant};

const MEETINGS: usize = 2000;
const PASSAGES: usize = 150;
const LONG: usize = 6000;
const WORDS: [&str; 16] = [
    "budget", "review", "quarter", "people", "plan", "the", "and", "numbers", "next", "week",
    "delivery", "risk", "margin", "branch", "report", "follow",
];

fn words(seed: usize) -> String {
    (0..18)
        .map(|i| WORDS[(seed * 7 + i * 13 + seed / 16) % WORDS.len()])
        .collect::<Vec<_>>()
        .join(" ")
}

/// Everything but the long transcript, in one transaction: saving 2,000
/// meetings one at a time would mostly measure the disk.
fn fill(f: &Fixture) -> String {
    let mut db = f.sql();
    db.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
    let tx = db.transaction().unwrap();
    for m in 0..MEETINGS {
        let id = format!("m{m:05}");
        tx.execute(
            "INSERT INTO meetings (id, title, title_search, origin, created_at_ms, duration_ms,
                 status, recovery, title_source)
             VALUES (?1, ?2, ?3, 'recorded', ?4, 3600000, 'ready', 'recoverable', 'default')",
            (
                &id,
                format!("Meeting {m}"),
                format!("meeting {m}"),
                m as i64,
            ),
        )
        .unwrap();
        for t in 0..2 {
            tx.execute(
                "INSERT INTO meeting_tracks (id, meeting_id, track_index, label)
                 VALUES (?1, ?2, ?3, 'Mic')",
                (format!("{id}t{t}"), &id, t),
            )
            .unwrap();
        }
        for s in 0..3 {
            tx.execute(
                "INSERT INTO speakers (id, meeting_id, name, color) VALUES (?1, ?2, ?3, ?4)",
                (format!("{id}s{s}"), &id, format!("Speaker {s}"), s),
            )
            .unwrap();
        }
        tx.execute(
            "INSERT INTO processing_jobs (id, meeting_id, state, position, created_at_ms)
             VALUES (?1, ?2, 'completed', ?3, 0)",
            (format!("{id}j"), &id, m as i64),
        )
        .unwrap();
        if m % 2 == 0 {
            tx.execute(
                "INSERT INTO summaries (meeting_id, content) VALUES (?1, ?2)",
                (&id, r#"{"overview":"What was agreed about the plan."}"#),
            )
            .unwrap();
        }
        // An hour on two microphones, kept by every fourth meeting.
        if m % 4 == 0 {
            let mut chunk = tx
                .prepare_cached(
                    "INSERT INTO audio_chunks (meeting_id, track_index, seq, start_us, end_us,
                         samples, gap_before, bytes) VALUES (?1, ?2, ?3, ?4, ?5, 160000, 0, 320076)",
                )
                .unwrap();
            for t in 0..2 {
                for seq in 0..360i64 {
                    chunk
                        .execute((&id, t, seq, seq * 10_000_000, (seq + 1) * 10_000_000))
                        .unwrap();
                }
            }
        }
        let mut insert = tx
            .prepare_cached(
                "INSERT INTO transcript_segments (id, meeting_id, position, track_index, start_ms,
                     end_ms, speaker_id, original_speaker_id, text, text_search, review)
                 VALUES (?1, ?2, ?3, 0, ?4, ?5, ?6, ?6, ?7, ?7, '[]')",
            )
            .unwrap();
        for p in 0..PASSAGES {
            let mut text = words(m * PASSAGES + p);
            if m == 1234 && p == 77 {
                text.push_str(" zanzibar");
            }
            insert
                .execute((
                    format!("{id}p{p}"),
                    &id,
                    p as i64,
                    p as i64 * 9000,
                    p as i64 * 9000 + 8000,
                    format!("{id}s{}", p % 3),
                    text,
                ))
                .unwrap();
        }
    }
    tx.commit().unwrap();
    drop(db);

    let (long, _) = f.meeting(2);
    let speakers: Vec<_> = (0..4)
        .map(|i| NewSpeaker {
            name: format!("Speaker {i}"),
        })
        .collect();
    let passages: Vec<_> = (0..LONG)
        .map(|i| segment(i as i64 * 5000, Some(i % 4), &words(i)))
        .collect();
    let started = Instant::now();
    f.store
        .replace_transcript(&long.id, &speakers, &passages, &UsedModels::default())
        .unwrap();
    report("save a transcript of 6,000 passages", started.elapsed());
    long.id
}

fn report(what: &str, took: Duration) {
    println!("{what:<52}{:>10.2} ms", took.as_secs_f64() * 1000.0);
}

/// The best of three, so that a cold cache is not what is measured.
fn time<T>(what: &str, mut run: impl FnMut() -> T) -> T {
    let mut best = Duration::MAX;
    let mut last = None;
    for _ in 0..3 {
        let started = Instant::now();
        last = Some(run());
        best = best.min(started.elapsed());
    }
    report(what, best);
    last.unwrap()
}

fn query(text: Option<&str>) -> MeetingQuery {
    MeetingQuery {
        text: text.map(str::to_owned),
        statuses: vec![],
        from_ms: None,
        to_ms: None,
        folder_id: None,
    }
}

#[test]
#[ignore = "a measurement, about a minute"]
fn a_large_library() {
    let f = Fixture::new();
    let started = Instant::now();
    let long = fill(&f);
    report("(making the library)", started.elapsed());

    let started = Instant::now();
    let f = f.reopen();
    report("open the store", started.elapsed());
    let store = &f.store;

    let all = time("list all meetings", || {
        store.list_meetings(&query(None)).unwrap()
    });
    assert_eq!(all.len(), MEETINGS + 1);
    let found = time("search, a word in every meeting", || {
        store.list_meetings(&query(Some("budget"))).unwrap()
    });
    assert_eq!(found.len(), MEETINGS + 1);
    let found = time("search, a word in one meeting", || {
        store.list_meetings(&query(Some("Zanzibar"))).unwrap()
    });
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].match_count, 1);
    let found = time("search, a word nobody said", || {
        store.list_meetings(&query(Some("xylophone"))).unwrap()
    });
    assert!(found.is_empty());
    let transcript = time("open the long transcript", || {
        store.transcript(&long).unwrap()
    });
    assert_eq!(transcript.segments.len(), LONG);
    time("meeting overview", || {
        store.meeting_overview(&long).unwrap()
    });
    time("jobs", || store.jobs().unwrap());
    time("library entries, all", || {
        store.meetings_in(&AssistantScope::All).unwrap()
    });
    time("summary backlog", || store.summary_backlog(200).unwrap());
    time("storage: holdings", || store.holdings().unwrap());
    time("storage: sizes", || store.sizes().unwrap());
    time("settings, 1,000 times", || {
        for _ in 0..1000 {
            store.settings().unwrap();
        }
    });
    time("one meeting, 1,000 times", || {
        for m in 0..1000 {
            store.meeting(&format!("m{m:05}")).unwrap();
        }
    });
    time("one job, 1,000 times", || {
        for m in 0..1000 {
            store.job(&format!("m{m:05}j")).unwrap();
        }
    });
    // What the queue and the writer ask while nothing is to be done.
    time("idle: claim the next job", || store.claim_next().unwrap());
    let quiet = Duration::ZERO;
    let unread = time("idle: the next meeting to index, none read", || {
        store.next_unread("model", 8, quiet, &[]).unwrap()
    });
    assert!(unread.is_some());
    time("next summary and waiting job, 1,000 times", || {
        for _ in 0..1000 {
            store.next_summary().unwrap();
            store.job_is_waiting().unwrap();
        }
    });
}
