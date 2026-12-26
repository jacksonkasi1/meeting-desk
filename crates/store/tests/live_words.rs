//! The words heard while recording: kept until the transcript is written.

mod common;

use common::*;
use md_types::*;

fn line(id: u32, text: &str) -> LiveLine {
    LiveLine {
        id,
        start_ms: i64::from(id) * 1000,
        text: text.into(),
        settled: false,
        speaker: id
            .is_multiple_of(16)
            .then_some(LiveSpeaker::Voice { number: 2 }),
    }
}

fn texts(f: &Fixture, id: &str) -> Vec<String> {
    let lines = f.store.live_words(id).unwrap();
    lines.into_iter().map(|l| l.text).collect()
}

#[test]
fn lines_are_saved_by_id_and_are_there_after_the_app_is_opened_again() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let words = [
        line(8, "Good morning"),
        line(16, "The budget is"),
        line(24, "x"),
    ];
    f.store.save_live_words(&m.id, &words).unwrap();
    // Heard better, and one taken back.
    let again = [line(16, "The budget is approved."), line(24, "")];
    f.store.save_live_words(&m.id, &again).unwrap();
    assert_eq!(f.store.next_live_line(&m.id).unwrap(), 17);

    let f = f.reopen();
    let lines = f.store.live_words(&m.id).unwrap();
    assert_eq!(
        texts(&f, &m.id),
        ["Good morning", "The budget is approved."]
    );
    assert!(lines.iter().all(|l| l.settled));
    assert_eq!(lines[0].speaker, None);
    assert_eq!(lines[1].speaker, Some(LiveSpeaker::Voice { number: 2 }));
    assert_eq!(lines[1].start_ms, 16_000);
    // Encrypted with everything else: no table can be read without the key.
    assert_eq!(f.count("SELECT count(*) FROM live_words"), 2);
}

#[test]
fn they_are_found_by_searching_until_the_transcript_has_the_words() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let (other, _) = f.meeting(1);
    f.store
        .save_live_words(&m.id, &[line(8, "The Budget is approved.")])
        .unwrap();
    f.store
        .save_live_words(&other.id, &[line(8, "Lunch at noon.")])
        .unwrap();
    let find = |text: &str| {
        let query = MeetingQuery {
            text: Some(text.into()),
            ..Default::default()
        };
        f.store.list_meetings(&query).unwrap()
    };
    let found = find("budget");
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].meeting.id, m.id);
    assert_eq!(found[0].match_count, 1);
    assert_eq!(
        found[0].match_excerpt.as_deref(),
        Some("The Budget is approved.")
    );

    // A transcript without words leaves them: they are all there is.
    f.store
        .replace_transcript(&m.id, &[], &[], &UsedModels::default())
        .unwrap();
    assert_eq!(texts(&f, &m.id).len(), 1);

    let written = [segment(0, Some(0), "The budget was approved.")];
    f.store
        .replace_transcript(&m.id, &speakers(1), &written, &UsedModels::default())
        .unwrap();
    assert!(texts(&f, &m.id).is_empty());
    assert_eq!(find("budget")[0].match_count, 1, "counted once, not twice");
    // Those of another meeting stay.
    assert_eq!(texts(&f, &other.id), ["Lunch at noon."]);
    f.store.clear_live_words(&other.id).unwrap();
    assert!(texts(&f, &other.id).is_empty());
}

#[test]
fn they_go_with_their_meeting() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    f.store.save_live_words(&m.id, &[line(8, "Hello")]).unwrap();
    f.store.delete_meeting(&m.id).unwrap();
    assert_eq!(f.count("SELECT count(*) FROM live_words"), 0);
    assert_eq!(
        code(f.store.save_live_words(&m.id, &[line(8, "Hello")])),
        ErrorCode::NotFound
    );
}
