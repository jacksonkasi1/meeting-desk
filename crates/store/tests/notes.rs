//! What a person writes about a meeting.

mod common;

use common::*;
use md_types::*;

fn text(text: &str) -> NoteBlock {
    NoteBlock::Text { text: text.into() }
}

/// The start of a PNG, followed by bytes that tell pictures apart.
fn png(width: u32, height: u32, rest: &[u8]) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    data.extend(width.to_be_bytes());
    data.extend(height.to_be_bytes());
    data.extend(rest);
    data
}

fn id_of(block: &NoteBlock) -> &str {
    match block {
        NoteBlock::Picture { id, .. } => id,
        NoteBlock::Text { .. } => panic!("expected a picture"),
    }
}

#[test]
fn notes_come_back_as_written() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    assert_eq!(
        f.store.notes(&m.id).unwrap(),
        MeetingNotes {
            meeting_id: m.id.clone(),
            blocks: vec![]
        }
    );

    let data = png(300, 200, b"one");
    let picture = f.store.add_note_picture(&m.id, &data).unwrap();
    assert!(matches!(
        picture,
        NoteBlock::Picture {
            width: 300,
            height: 200,
            ..
        }
    ));
    assert!(f.store.notes(&m.id).unwrap().blocks.is_empty(), "not saved");

    let first = text("  Ask வணக்கம்\n\nhttps://example.com/a?b=c ");
    // The size is taken from the picture, whatever the page says.
    let wrong_size = NoteBlock::Picture {
        id: id_of(&picture).into(),
        width: 9,
        height: 0,
    };
    let blocks = [first.clone(), wrong_size, text(" \n"), text("Then")];
    f.store.save_notes(&m.id, &blocks).unwrap();
    let f = f.reopen();
    let expected = [first, picture.clone(), text("Then")];
    assert_eq!(f.store.notes(&m.id).unwrap().blocks, expected);
    let kept = f.store.note_picture(&m.id, id_of(&picture)).unwrap();
    assert_eq!((kept.media_type.as_str(), kept.data), ("image/png", data));

    f.store.save_notes(&m.id, &[text("Only this")]).unwrap();
    assert_eq!(f.store.notes(&m.id).unwrap().blocks, [text("Only this")]);
    f.store.save_notes(&m.id, &[]).unwrap();
    assert!(f.store.notes(&m.id).unwrap().blocks.is_empty());
}

#[test]
fn unused_pictures_stay_until_the_next_start() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let add = |rest: &[u8]| f.store.add_note_picture(&m.id, &png(2, 2, rest)).unwrap();
    let (kept, removed) = (add(b"kept"), add(b"removed"));
    let both = [kept.clone(), removed.clone()];
    f.store.save_notes(&m.id, &both).unwrap();
    f.store
        .save_notes(&m.id, std::slice::from_ref(&kept))
        .unwrap();
    // Undo in the editor.
    f.store.save_notes(&m.id, &both).unwrap();
    assert_eq!(f.store.notes(&m.id).unwrap().blocks, both);

    f.store
        .save_notes(&m.id, std::slice::from_ref(&kept))
        .unwrap();
    let f = f.reopen();
    assert!(f.store.note_picture(&m.id, id_of(&kept)).is_ok());
    let gone = f.store.note_picture(&m.id, id_of(&removed));
    assert_eq!(code(gone), ErrorCode::NotFound);
}

#[test]
fn only_pictures_of_the_same_meeting_can_be_used() {
    let f = Fixture::new();
    let (mine, _) = f.meeting(1);
    let (other, _) = f.meeting(1);
    let foreign = f
        .store
        .add_note_picture(&other.id, &png(2, 2, b""))
        .unwrap();
    f.store.save_notes(&mine.id, &[text("Before")]).unwrap();

    let unknown = NoteBlock::Picture {
        id: "nope".into(),
        width: 1,
        height: 1,
    };
    for bad in [foreign.clone(), unknown] {
        let saved = f.store.save_notes(&mine.id, &[text("After"), bad]);
        assert_eq!(code(saved), ErrorCode::InvalidInput);
        assert_eq!(f.store.notes(&mine.id).unwrap().blocks, [text("Before")]);
    }
    let read = f.store.note_picture(&mine.id, id_of(&foreign));
    assert_eq!(code(read), ErrorCode::NotFound);
}

#[test]
fn notes_have_bounds() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let save = |blocks: &[NoteBlock]| f.store.save_notes(&m.id, blocks);

    // Characters, not bytes, and of all blocks together.
    let half = text(&"க".repeat(100_000));
    save(&[half.clone(), half.clone()]).unwrap();
    let error = save(&[half.clone(), half, text("secret")]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert!(!format!("{error:?}").contains("secret"));

    save(&vec![text("a"); 1000]).unwrap();
    assert_eq!(code(save(&vec![text("a"); 1001])), ErrorCode::InvalidInput);
    assert_eq!(f.store.notes(&m.id).unwrap().blocks.len(), 1000);

    let add = |data: &[u8]| f.store.add_note_picture(&m.id, data);
    let mut large = png(2, 2, b"");
    large.resize(10 * 1024 * 1024, 0);
    add(&large).unwrap();
    large.push(0);
    for bad in [&large[..], b"<svg/>", b"", &png(20_001, 2, b"")] {
        assert_eq!(code(add(bad)), ErrorCode::InvalidInput);
    }
    for _ in 1..50 {
        add(&png(2, 2, b"")).unwrap();
    }
    assert_eq!(code(add(&png(2, 2, b""))), ErrorCode::InvalidInput);
    // None of them is used, so a new start makes room.
    let f = f.reopen();
    f.store.add_note_picture(&m.id, &png(2, 2, b"")).unwrap();
}

#[test]
fn notes_are_deleted_with_their_meeting_and_only_then() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    let (kept, _) = f.meeting(1);
    // While it is being recorded.
    write_blocks(&f.store, &m.id, &tracks[0], 2);
    for id in [&m.id, &kept.id] {
        let picture = f.store.add_note_picture(id, &png(2, 2, b"")).unwrap();
        f.store.save_notes(id, &[text("Mine"), picture]).unwrap();
    }
    let before = f.store.notes(&m.id).unwrap();

    f.store.finish_audio(&m.id).unwrap();
    f.store.enqueue(&m.id).unwrap();
    for words in ["one", "two"] {
        f.store
            .replace_transcript(
                &m.id,
                &[],
                &[segment(0, None, words)],
                &UsedModels::default(),
            )
            .unwrap();
    }
    f.store.dispose_audio(&m.id).unwrap();
    assert_eq!(f.store.notes(&m.id).unwrap(), before);

    f.store.delete_meeting(&m.id).unwrap();
    for table in ["note_blocks", "note_pictures"] {
        let rows = |filter: &str| f.count(&format!("SELECT count(*) FROM {table} {filter}"));
        assert_eq!(rows(&format!("WHERE meeting_id = '{}'", m.id)), 0);
        assert!(rows("") > 0, "the other meeting keeps its own");
    }
    let picture = png(2, 2, b"");
    for gone in [
        code(f.store.notes(&m.id)),
        code(f.store.save_notes(&m.id, &[])),
        code(f.store.add_note_picture(&m.id, &picture)),
    ] {
        assert_eq!(gone, ErrorCode::NotFound);
    }
}

#[test]
fn the_meeting_search_finds_notes() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    f.store
        .replace_transcript(
            &m.id,
            &[],
            &[segment(0, None, "We spoke about growth")],
            &UsedModels::default(),
        )
        .unwrap();
    let picture = f.store.add_note_picture(&m.id, &png(2, 2, b"")).unwrap();
    let blocks = [
        text("Growth looks odd"),
        picture,
        text("Ask Ravi:\n\n  क\u{93c}र्ज की समीक्षा, 100%"),
    ];
    f.store.save_notes(&m.id, &blocks).unwrap();
    let find = |words: &str| {
        let query = MeetingQuery {
            text: Some(words.into()),
            ..Default::default()
        };
        let mut found = f.store.list_meetings(&query).unwrap();
        found.pop().map(|i| (i.match_count, i.match_excerpt))
    };
    let excerpt = |text: &str| Some(text.to_owned());
    // The transcript speaks first, and both are counted.
    assert_eq!(find("GROWTH"), Some((2, excerpt("We spoke about growth"))));
    assert_eq!(find("odd"), Some((1, excerpt("Growth looks odd"))));
    let ravi = "Ask Ravi: क\u{93c}र्ज की समीक्षा, 100%";
    assert_eq!(find("ravi: \u{958}र्ज"), Some((1, excerpt(ravi))));
    assert_eq!(find("100%"), Some((1, excerpt(ravi))));
    assert_eq!(find("quarterly"), Some((0, None)), "the title alone");
    assert_eq!(find("picture"), None);

    f.store.save_notes(&m.id, &[]).unwrap();
    assert_eq!(find("odd"), None);
}
