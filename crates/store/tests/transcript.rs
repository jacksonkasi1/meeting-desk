mod common;

use common::*;
use md_store::*;
use md_types::*;

/// Everything a person can see, for comparing before and after undo.
fn view(f: &Fixture, id: &str) -> (Vec<Speaker>, Vec<Segment>) {
    let t = f.store.transcript(id).unwrap();
    assert_eq!(t.meeting.speaker_count as usize, t.speakers.len());
    (t.speakers, t.segments)
}

fn sample(f: &Fixture) -> String {
    let (m, _) = f.meeting(1);
    let mut unsure = segment(2000, Some(1), "third");
    unsure.review = vec![ReviewReason::UncertainSpeaker, ReviewReason::LowConfidence];
    let segments = [
        segment(1000, Some(0), "second"),
        segment(0, Some(0), "first"),
        unsure,
        segment(3000, None, ""),
    ];
    f.store
        .replace_transcript(&m.id, &speakers(2), &segments, &UsedModels::default())
        .unwrap();
    m.id
}

#[test]
fn a_transcript_is_read_back_in_time_order() {
    let f = Fixture::new();
    let id = sample(&f);
    let f = f.reopen();
    let t = f.store.transcript(&id).unwrap();
    assert_eq!(
        t.segments
            .iter()
            .map(|s| s.text.as_str())
            .collect::<Vec<_>>(),
        ["first", "second", "third", ""]
    );
    assert_eq!(t.tracks.len(), 1);
    assert!(!t.can_undo);
    let s = &t.speakers[0];
    assert_eq!(
        (
            s.name.as_str(),
            s.renamed,
            s.color,
            s.segment_count,
            s.speech_ms
        ),
        ("Speaker 1", false, 0, 2, 2000)
    );
    assert_eq!(t.segments[0].speaker_id, t.segments[0].original_speaker_id);
    f.store.verify_transcript(&id, 4).unwrap();
    assert!(f.store.verify_transcript(&id, 5).is_err());
    assert_eq!(
        f.store.segment(&t.segments[0].id).unwrap(),
        (id, t.segments[0].clone())
    );
    assert_eq!(code(f.store.segment("nope")), ErrorCode::NotFound);
}

#[test]
fn a_failed_replacement_keeps_the_old_transcript() {
    let f = Fixture::new();
    let id = sample(&f);
    let first = f.store.transcript(&id).unwrap().segments[0].id.clone();
    f.store.edit_segment(&first, "corrected").unwrap();
    let before = view(&f, &id);
    for bad in [
        segment(0, Some(9), "x"),
        NewSegment {
            end_ms: -1,
            ..segment(0, None, "x")
        },
    ] {
        let result = f.store.replace_transcript(
            &id,
            &speakers(1),
            &[segment(0, Some(0), "new"), bad],
            &UsedModels::default(),
        );
        assert_eq!(code(result), ErrorCode::InvalidInput);
        assert_eq!(view(&f, &id), before);
        assert!(f.store.transcript(&id).unwrap().can_undo);
    }
    f.store
        .replace_transcript(
            &id,
            &speakers(1),
            &[segment(0, Some(0), "new")],
            &UsedModels::default(),
        )
        .unwrap();
    let t = f.store.transcript(&id).unwrap();
    assert_eq!(
        (t.segments.len(), t.speakers.len(), t.can_undo),
        (1, 1, false)
    );
}

/// Applies each kind of edit, checks it, and checks that undo restores the
/// exact earlier state.
#[test]
fn every_edit_can_be_undone() {
    let f = Fixture::new();
    let id = sample(&f);
    let start = f.store.transcript(&id).unwrap();
    let ids: Vec<String> = start.segments.iter().map(|s| s.id.clone()).collect();
    let original: Vec<_> = start
        .segments
        .iter()
        .map(|s| s.original_speaker_id.clone())
        .collect();
    let (one, two) = (start.speakers[0].id.clone(), start.speakers[1].id.clone());
    let s = &f.store;
    type Edit<'a> = Box<dyn Fn() -> Result<String> + 'a>;
    type Check<'a> = Box<dyn Fn(&[Speaker], &[Segment]) + 'a>;
    let edits: Vec<(Edit, Check)> = vec![
        (
            Box::new(|| s.set_flag(&ids[2], false)),
            Box::new(|_, g| assert!(g[2].review.is_empty())),
        ),
        (
            Box::new(|| s.edit_segment(&ids[2], "third!")),
            Box::new(|_, g| {
                assert_eq!((g[2].text.as_str(), g[2].edited), ("third!", true));
                assert_eq!(g[2].review, [ReviewReason::UncertainSpeaker]);
            }),
        ),
        (
            Box::new(|| s.reassign_segment(&ids[2], Some(&one))),
            Box::new(|p, g| {
                assert_eq!(g[2].speaker_id.as_ref(), Some(&one));
                assert_eq!(g[2].review, [ReviewReason::LowConfidence]);
                assert_eq!((p[0].segment_count, p[1].segment_count), (3, 0));
            }),
        ),
        (
            Box::new(|| s.reassign_segment(&ids[0], None)),
            Box::new(|_, g| assert!(g[0].speaker_id.is_none())),
        ),
        (
            Box::new(|| s.reassign_to_new_speaker(&ids[3], " Asha ")),
            Box::new(|p, g| {
                assert_eq!(
                    (p[2].name.as_str(), p[2].renamed, p[2].color),
                    ("Asha", true, 2)
                );
                assert_eq!(g[3].speaker_id.as_ref(), Some(&p[2].id));
            }),
        ),
        (
            Box::new(|| s.set_flag(&ids[0], true)),
            Box::new(|_, g| assert_eq!(g[0].review, [ReviewReason::Manual])),
        ),
        (
            Box::new(|| s.rename_speaker(&one, "Ravi")),
            Box::new(|p, _| {
                assert_eq!((p[0].name.as_str(), p[0].renamed), ("Ravi", true));
            }),
        ),
        (
            Box::new(|| s.merge_speakers(&one, &two)),
            Box::new(|p, g| {
                assert_eq!(p.len(), 1);
                assert_eq!(
                    (p[0].id.as_str(), p[0].segment_count, p[0].speech_ms),
                    (two.as_str(), 3, 3000)
                );
                assert!(g[..3].iter().all(|x| x.speaker_id.as_ref() == Some(&two)));
            }),
        ),
    ];
    let same_identity = |g: &[Segment]| {
        assert_eq!(g.iter().map(|x| x.id.clone()).collect::<Vec<_>>(), ids);
        assert_eq!(
            g.iter()
                .map(|x| x.original_speaker_id.clone())
                .collect::<Vec<_>>(),
            original
        );
    };

    // One at a time.
    let before = view(&f, &id);
    for (edit, check) in &edits {
        assert_eq!(edit().unwrap(), id);
        let after = view(&f, &id);
        check(&after.0, &after.1);
        same_identity(&after.1);
        assert!(s.undo(&id).unwrap());
        assert_eq!(view(&f, &id), before);
    }
    assert!(!s.undo(&id).unwrap());

    // All together, then back step by step.
    let mut states = vec![before];
    for (edit, _) in &edits {
        edit().unwrap();
        same_identity(&view(&f, &id).1);
        states.push(view(&f, &id));
    }
    for expected in states.iter().rev().skip(1) {
        assert!(s.undo(&id).unwrap());
        assert_eq!(&view(&f, &id), expected);
    }
    assert!(!f.store.transcript(&id).unwrap().can_undo);
}

#[test]
fn edits_that_change_nothing_leave_nothing_to_undo() {
    let f = Fixture::new();
    let id = sample(&f);
    let t = f.store.transcript(&id).unwrap();
    f.store.edit_segment(&t.segments[0].id, "first").unwrap();
    f.store.set_flag(&t.segments[0].id, false).unwrap();
    f.store
        .rename_speaker(&t.speakers[0].id, "Speaker 1")
        .unwrap();
    assert!(!f.store.transcript(&id).unwrap().can_undo);
}

#[test]
fn edited_text_is_what_search_finds() {
    let f = Fixture::new();
    let id = sample(&f);
    let segment = f.store.transcript(&id).unwrap().segments[0].id.clone();
    let hits = |text: &str| {
        let query = MeetingQuery {
            text: Some(text.into()),
            ..Default::default()
        };
        f.store.list_meetings(&query).unwrap().len()
    };
    f.store.edit_segment(&segment, "ledger").unwrap();
    assert_eq!((hits("LEDGER"), hits("first")), (1, 0));
    f.store.undo(&id).unwrap();
    assert_eq!((hits("ledger"), hits("first")), (0, 1));
}

#[test]
fn speakers_of_different_meetings_do_not_mix() {
    let f = Fixture::new();
    let (a, b) = (sample(&f), sample(&f));
    let (a, b) = (
        f.store.transcript(&a).unwrap(),
        f.store.transcript(&b).unwrap(),
    );
    let (mine, other) = (&a.speakers[0].id, &b.speakers[0].id);
    assert_eq!(
        code(f.store.merge_speakers(mine, other)),
        ErrorCode::InvalidInput
    );
    assert_eq!(
        code(f.store.merge_speakers(mine, mine)),
        ErrorCode::InvalidInput
    );
    assert_eq!(
        code(f.store.reassign_segment(&a.segments[0].id, Some(other))),
        ErrorCode::InvalidInput
    );
    f.store.merge_speakers(mine, &a.speakers[1].id).unwrap();
    // A merged speaker is no longer a choice.
    assert_eq!(
        code(f.store.reassign_segment(&a.segments[0].id, Some(mine))),
        ErrorCode::NotFound
    );
    assert_eq!(code(f.store.undo("nope")), ErrorCode::NotFound);
}
