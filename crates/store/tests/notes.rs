//! What a person writes about a meeting, and the files kept with it.

mod common;

use common::*;
use md_types::*;
use serde_json::{json, Value};

/// The start of a PNG, followed by bytes that tell pictures apart.
fn png(width: u32, height: u32, rest: &[u8]) -> Vec<u8> {
    let mut data = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    data.extend(width.to_be_bytes());
    data.extend(height.to_be_bytes());
    data.extend(rest);
    data
}

fn node(file: &NoteFile) -> Value {
    match file {
        NoteFile::Picture { id, width, height } => json!({
            "type": "picture", "attrs": { "id": id, "width": width, "height": height },
        }),
        NoteFile::Document { id, name, bytes } => json!({
            "type": "file", "attrs": { "id": id, "name": name, "bytes": bytes },
        }),
    }
}

fn id_of(file: &NoteFile) -> &str {
    match file {
        NoteFile::Picture { id, .. } | NoteFile::Document { id, .. } => id,
    }
}

fn save(f: &Fixture, meeting: &str, content: &[Value]) -> Result<()> {
    f.store.save_notes_document(meeting, &document(content))
}

fn saved(f: &Fixture, meeting: &str) -> Option<Value> {
    f.store.notes_document(meeting).unwrap().doc
}

#[test]
fn notes_come_back_as_written() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    assert_eq!(saved(&f, &m.id), None);

    let data = png(300, 200, b"one");
    let picture = f.store.add_note_picture(&m.id, &data).unwrap();
    let NoteFile::Picture { width, height, .. } = picture else {
        panic!("expected a picture");
    };
    assert_eq!((width, height), (300, 200));
    assert_eq!(saved(&f, &m.id), None, "not saved");

    let content = [
        paragraph("  Ask வணக்கம் 👩‍👩‍👧  "),
        node(&picture),
        json!({ "type": "paragraph" }),
        json!({ "type": "heading", "attrs": { "level": 3 }, "content": [{ "type": "text", "text": "Then",
            "marks": [{ "type": "bold" }, { "type": "link", "attrs": { "href": "https://a.example" } }] }] }),
    ];
    save(&f, &m.id, &content).unwrap();
    let f = f.reopen();
    assert_eq!(saved(&f, &m.id), Some(document(&content)));
    assert_eq!(
        f.store.notes_blocks(&m.id).unwrap(),
        ["  Ask வணக்கம் 👩‍👩‍👧  ", "", "### [**Then**](https://a.example)"]
    );
    let kept = f.store.note_picture(&m.id, id_of(&picture)).unwrap();
    assert_eq!((kept.media_type.as_str(), kept.data), ("image/png", data));

    // What an editor shows before anything is written.
    save(&f, &m.id, &[json!({ "type": "paragraph" })]).unwrap();
    assert_eq!(saved(&f, &m.id), None);
    assert!(f.store.notes_blocks(&m.id).unwrap().is_empty());
}

/// The window sends null once everything was taken out.
#[test]
fn notes_can_be_emptied() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    save(&f, &m.id, &[paragraph("secret")]).unwrap();
    f.store.save_notes_document(&m.id, &Value::Null).unwrap();
    assert_eq!(saved(&f, &m.id), None);
    assert_eq!(f.count("SELECT count(*) FROM note_texts"), 0);
    let gone = f.store.save_notes_document("gone", &Value::Null);
    assert_eq!(code(gone), ErrorCode::NotFound);
}

#[test]
fn unused_pictures_and_files_stay_until_the_next_start() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let picture = |rest: &[u8]| f.store.add_note_picture(&m.id, &png(2, 2, rest)).unwrap();
    let file = |name| f.store.add_note_file(&m.id, name, b"x".to_vec()).unwrap();
    let kept = [node(&picture(b"kept")), node(&file("kept.txt"))];
    let removed = [picture(b"removed"), file("removed.txt")];
    let mut all = kept.to_vec();
    all.extend(removed.iter().map(node));
    save(&f, &m.id, &all).unwrap();
    save(&f, &m.id, &kept).unwrap();
    // Undo in the editor.
    save(&f, &m.id, &all).unwrap();
    assert_eq!(saved(&f, &m.id), Some(document(&all)));

    save(&f, &m.id, &kept).unwrap();
    let f = f.reopen();
    save(&f, &m.id, &kept).unwrap();
    let gone = f.store.note_picture(&m.id, id_of(&removed[0]));
    assert_eq!(code(gone), ErrorCode::NotFound);
    let gone = f.store.note_file(&m.id, id_of(&removed[1]));
    assert_eq!(code(gone), ErrorCode::NotFound);
}

#[test]
fn only_pictures_and_files_of_the_same_meeting_can_be_used() {
    let f = Fixture::new();
    let (mine, _) = f.meeting(1);
    let (other, _) = f.meeting(1);
    let picture = f
        .store
        .add_note_picture(&other.id, &png(2, 2, b""))
        .unwrap();
    let file = f
        .store
        .add_note_file(&other.id, "a.txt", b"theirs".to_vec())
        .unwrap();
    save(&f, &mine.id, &[paragraph("Before")]).unwrap();

    let unknown = json!({ "type": "picture", "attrs": { "id": "nope", "width": 1, "height": 1 } });
    for bad in [node(&picture), node(&file), unknown] {
        let result = save(&f, &mine.id, &[paragraph("After"), bad]);
        assert_eq!(code(result), ErrorCode::InvalidInput);
        assert_eq!(saved(&f, &mine.id), Some(document(&[paragraph("Before")])));
    }
    let read = f.store.note_picture(&mine.id, id_of(&picture));
    assert_eq!(code(read), ErrorCode::NotFound);
    let read = f.store.note_file(&mine.id, id_of(&file));
    assert_eq!(code(read), ErrorCode::NotFound);
}

#[test]
fn notes_have_bounds() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);

    // Characters, not bytes, and of all blocks together.
    let half = paragraph(&"க".repeat(100_000));
    save(&f, &m.id, &[half.clone(), half.clone()]).unwrap();
    let error = save(&f, &m.id, &[half.clone(), half, paragraph("secret")]).unwrap_err();
    assert_eq!(error.code, ErrorCode::InvalidInput);
    assert!(!format!("{error:?}").contains("secret"));

    // Two nodes each.
    save(&f, &m.id, &vec![paragraph("a"); 2500]).unwrap();
    let more = save(&f, &m.id, &vec![paragraph("a"); 2501]);
    assert_eq!(code(more), ErrorCode::InvalidInput);
    assert_eq!(f.store.notes_blocks(&m.id).unwrap().len(), 2500);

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
fn files_are_kept_with_their_text() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let add = |name: &str, data: &[u8]| f.store.add_note_file(&m.id, name, data.to_vec());
    let plan = add("/Users/me/Plan.md", "# பட்ஜெட்\n\n\n\nTwo".as_bytes()).unwrap();
    let NoteFile::Document { id, name, bytes } = &plan else {
        panic!("expected a file");
    };
    assert_eq!((name.as_str(), *bytes), ("Plan.md", 30));
    // Attached all the same, without text.
    let damaged = add("Damaged.pdf", b"%PDF-1.7 nothing more").unwrap();
    // What it is, not what it is called.
    let picture = add("picture.txt", &png(2, 3, b"")).unwrap();
    assert!(matches!(picture, NoteFile::Picture { height: 3, .. }));

    assert!(
        f.store.attached_text(&m.id).unwrap().is_empty(),
        "not saved"
    );
    save(&f, &m.id, &[node(&plan), node(&damaged), node(&picture)]).unwrap();
    let f = f.reopen();
    assert_eq!(
        f.store.attached_text(&m.id).unwrap(),
        [("Plan.md".to_owned(), "# பட்ஜெட்\n\nTwo".to_owned())]
    );
    let kept = f.store.note_file(&m.id, id).unwrap();
    assert_eq!(kept.media_type, "text/markdown");
    assert_eq!(kept.data, "# பட்ஜெட்\n\n\n\nTwo".as_bytes());
    assert_eq!(f.store.note_file_name(&m.id, id).unwrap(), "Plan.md");
}

#[test]
fn files_have_bounds() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let add = |name: &str, size: usize| f.store.add_note_file(&m.id, name, vec![b'a'; size]);
    let most = 25 * 1024 * 1024;
    for (name, size) in [
        ("a.txt", most + 1),
        ("a.txt", 0),
        ("a.exe", 5),
        ("a.html", 5),
        ("a", 5),
        ("pdf", 5),
    ] {
        assert_eq!(code(add(name, size)), ErrorCode::InvalidInput, "{name}");
    }
    add("a.pdf", most).unwrap();
    for _ in 1..20 {
        add("a.txt", 1).unwrap();
    }
    assert_eq!(code(add("a.txt", 1)), ErrorCode::InvalidInput);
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
        let file = f
            .store
            .add_note_file(id, "a.txt", b"words".to_vec())
            .unwrap();
        save(&f, id, &[paragraph("Mine"), node(&picture), node(&file)]).unwrap();
    }
    let before = saved(&f, &m.id);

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
    assert_eq!(saved(&f, &m.id), before);

    f.store.delete_meeting(&m.id).unwrap();
    for table in ["notes", "note_texts", "note_pictures", "note_files"] {
        let rows = |filter: &str| f.count(&format!("SELECT count(*) FROM {table} {filter}"));
        assert_eq!(rows(&format!("WHERE meeting_id = '{}'", m.id)), 0);
        assert!(rows("") > 0, "the other meeting keeps its own");
    }
    for gone in [
        code(f.store.notes_document(&m.id)),
        code(f.store.notes_blocks(&m.id)),
        code(save(&f, &m.id, &[])),
        code(f.store.add_note_picture(&m.id, &png(2, 2, b""))),
        code(f.store.add_note_file(&m.id, "a.txt", b"x".to_vec())),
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
    let list = json!({ "type": "bulletList", "content": [
        { "type": "listItem", "content": [paragraph("  क\u{93c}र्ज की समीक्षा, 100%")] },
    ]});
    let content = [
        paragraph("Growth looks odd"),
        node(&picture),
        paragraph("Ask Ravi:"),
        json!({ "type": "paragraph" }),
        list,
    ];
    save(&f, &m.id, &content).unwrap();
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
    assert_eq!(find("bulletList"), None);

    save(&f, &m.id, &[]).unwrap();
    assert_eq!(find("odd"), None);
}
