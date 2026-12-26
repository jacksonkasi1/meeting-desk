//! Notes without a meeting: saving, history, deleting, and adding to one.

mod common;

use common::*;
use md_types::*;
use serde_json::{json, Value};
use std::slice::from_ref;

fn note(f: &Fixture, words: &str) -> String {
    let id = f.store.new_quick_note().unwrap();
    save(f, &id, &[paragraph(words)]);
    id
}

/// Saves over whatever is there.
fn save(f: &Fixture, id: &str, content: &[Value]) -> QuickNoteSaved {
    save_as(f, id, content, false)
}

fn save_as(f: &Fixture, id: &str, content: &[Value], keep: bool) -> QuickNoteSaved {
    let base = f.store.quick_note(id).unwrap().revision;
    let doc = document(content);
    f.store.save_quick_note(id, &doc, base, keep).unwrap()
}

fn versions(f: &Fixture, id: &str) -> Vec<(u32, String)> {
    let versions = f.store.quick_note_versions(id).unwrap();
    versions
        .into_iter()
        .map(|v| (v.version, v.excerpt))
        .collect()
}

fn ids(notes: Vec<QuickNoteInfo>) -> Vec<String> {
    notes.into_iter().map(|n| n.id).collect()
}

fn list(f: &Fixture) -> Vec<String> {
    ids(f.store.quick_notes(None).unwrap())
}

#[test]
fn a_note_comes_back_as_written() {
    let f = Fixture::new();
    let id = f.store.new_quick_note().unwrap();
    let empty = f.store.quick_note(&id).unwrap();
    assert_eq!((empty.doc, empty.revision), (None, 0));
    assert_eq!(empty.info.title, "");

    let picture = f
        .store
        .add_quick_note_picture(&id, &png(3, 2, b"x"))
        .unwrap();
    let content = [
        json!({ "type": "paragraph" }),
        node(&picture),
        paragraph("  வணக்கம்   Ravi "),
        paragraph("more"),
    ];
    let saved = save(&f, &id, &content);
    assert_eq!(saved.revision, 1);
    assert_eq!(saved.info.title, "வணக்கம் Ravi");
    let f = f.reopen();
    let back = f.store.quick_note(&id).unwrap();
    assert_eq!(back.doc, Some(document(&content)));
    assert_eq!((back.info, back.revision), (saved.info, 1));

    // The same again is no change.
    assert_eq!(save(&f, &id, &content).revision, 1);
    let long = save(&f, &id, &[paragraph(&"word ".repeat(40))]).info.title;
    assert!(long.ends_with("word…") && long.chars().count() <= 81);
    let saved = f
        .store
        .save_quick_note(&id, &Value::Null, 2, false)
        .unwrap();
    assert_eq!((saved.revision, saved.info.title.as_str()), (3, ""));
    assert_eq!(f.store.quick_note(&id).unwrap().doc, None);
}

#[test]
fn an_old_base_and_unknown_kinds_are_refused() {
    let f = Fixture::new();
    let id = note(&f, "newest");
    let try_save = |doc: Value, base| f.store.save_quick_note(&id, &doc, base, false);
    for base in [0, 2] {
        let old = try_save(document(&[paragraph("secret")]), base);
        assert_eq!(code(old), ErrorCode::InvalidState);
    }
    for bad in [
        json!({ "type": "doc", "content": [{ "type": "script", "text": "secret" }] }),
        document(&[json!({ "type": "table" })]),
        document(&[json!({ "type": "picture", "attrs": { "id": "no", "width": 1, "height": 1 } })]),
        document(&[paragraph(&"secret".repeat(40_000))]),
    ] {
        let error = try_save(bad, 1).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidInput);
        assert!(!format!("{error:?}").contains("secret"));
    }
    let now = f.store.quick_note(&id).unwrap();
    assert_eq!(now.doc, Some(document(&[paragraph("newest")])));
    assert_eq!(now.revision, 1);
    assert!(versions(&f, &id).is_empty());
}

#[test]
fn the_history_keeps_what_matters() {
    let f = Fixture::new();
    let id = note(&f, "one two three four");
    save(&f, &id, &[paragraph("one two three four five")]);
    assert!(versions(&f, &id).is_empty(), "just typing");

    save(&f, &id, &[paragraph("one two")]);
    let removed = (1, "one two three four five".to_owned());
    assert_eq!(versions(&f, &id), from_ref(&removed), "more than half");
    save_as(&f, &id, &[paragraph("One, two.")], true);
    let transformed = (2, "one two".to_owned());
    assert_eq!(versions(&f, &id), [transformed.clone(), removed.clone()]);

    save(&f, &id, &[paragraph("One, two, three.")]);
    assert_eq!(versions(&f, &id).len(), 2, "the last one is new");
    let old = "UPDATE quick_note_versions SET kept_at_ms = kept_at_ms - 601000";
    f.sql().execute(old, []).unwrap();
    save(&f, &id, &[paragraph("One, two, three, four.")]);
    assert_eq!(versions(&f, &id)[0], (3, "One, two, three.".to_owned()));

    // Without any, the age of the note counts.
    let id = note(&f, "yesterday");
    let old = "UPDATE quick_notes SET created_at_ms = created_at_ms - 601000";
    f.sql().execute(old, []).unwrap();
    save(&f, &id, &[paragraph("yesterday and today")]);
    assert_eq!(versions(&f, &id), [(1, "yesterday".to_owned())]);
}

#[test]
fn an_earlier_version_can_be_brought_back() {
    let f = Fixture::new();
    let id = note(&f, "first");
    save_as(&f, &id, &[paragraph("second")], true);
    let first = document(&[paragraph("first")]);
    assert_eq!(f.store.quick_note_version(&id, 1).unwrap(), first);
    let back = f.store.restore_quick_note_version(&id, 1).unwrap();
    assert_eq!((back.doc, back.revision), (Some(first), 3));
    assert_eq!(back.info.title, "first");
    assert_eq!(versions(&f, &id)[0], (2, "second".to_owned()));
    let found = f.store.quick_notes(Some("first")).unwrap();
    assert_eq!(ids(found), from_ref(&id));

    let other = note(&f, "other");
    for gone in [(&id, 9), (&other, 1)] {
        let version = f.store.quick_note_version(gone.0, gone.1);
        assert_eq!(code(version), ErrorCode::NotFound);
        let restored = f.store.restore_quick_note_version(gone.0, gone.1);
        assert_eq!(code(restored), ErrorCode::NotFound);
    }
}

#[test]
fn only_the_last_fifty_versions_stay() {
    let f = Fixture::new();
    let id = note(&f, "text 0");
    for i in 1..=60 {
        save_as(&f, &id, &[paragraph(&format!("text {i}"))], true);
    }
    let kept = versions(&f, &id);
    assert_eq!(kept.len(), 50);
    assert_eq!(kept[0], (60, "text 59".to_owned()));
    assert_eq!(kept[49], (11, "text 10".to_owned()));
    // The oldest makes room for the present one, and still comes back.
    let back = f.store.restore_quick_note_version(&id, 11).unwrap();
    assert_eq!(back.info.title, "text 10");
    assert_eq!(versions(&f, &id).len(), 50);
}

#[test]
fn a_deleted_note_can_be_restored_until_the_next_start() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let [back, gone] = ["back", "gone"].map(|words| note(&f, words));
    f.store
        .add_quick_note_file(&gone, "a.txt", b"x".to_vec())
        .unwrap();
    f.store.attach_quick_note(&gone, Some(&m.id)).unwrap();
    save_as(&f, &gone, &[paragraph("gone now")], true);
    for id in [&back, &gone] {
        f.store.delete_quick_note(id).unwrap();
    }
    assert!(list(&f).is_empty());
    assert!(f.store.quick_notes(Some("back")).unwrap().is_empty());
    assert!(f.store.quick_notes_of(&m.id).unwrap().is_empty());
    for hidden in [
        code(f.store.quick_note(&back)),
        code(f.store.save_quick_note(&back, &Value::Null, 1, false)),
        code(f.store.quick_note_versions(&back)),
        code(f.store.attach_quick_note(&back, None)),
        code(f.store.add_quick_note_picture(&back, &png(1, 1, b""))),
    ] {
        assert_eq!(hidden, ErrorCode::NotFound);
    }
    f.store.restore_quick_note(&back).unwrap();
    assert_eq!(list(&f), from_ref(&back));

    let f = f.reopen();
    assert_eq!(list(&f), [back]);
    assert_eq!(code(f.store.restore_quick_note(&gone)), ErrorCode::NotFound);
    for table in ["versions", "files"] {
        assert_eq!(
            f.count(&format!("SELECT count(*) FROM quick_note_{table}")),
            0
        );
    }
    assert_eq!(f.count("SELECT count(*) FROM quick_note_texts"), 1);
}

#[test]
fn a_deleted_meeting_leaves_its_quick_notes() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let (other, _) = f.meeting(1);
    let [mine, theirs, free] = ["mine", "theirs", "free"].map(|words| note(&f, words));
    f.store.attach_quick_note(&mine, Some(&m.id)).unwrap();
    f.store.attach_quick_note(&theirs, Some(&other.id)).unwrap();
    f.store.attach_quick_note(&free, Some(&m.id)).unwrap();
    f.store.attach_quick_note(&free, None).unwrap();
    let missing = f.store.attach_quick_note(&mine, Some("gone"));
    assert_eq!(code(missing), ErrorCode::NotFound);
    let of = |id: &str| ids(f.store.quick_notes_of(id).unwrap());
    assert_eq!(of(&m.id), from_ref(&mine));

    let before = f.store.quick_note(&mine).unwrap();
    f.store.delete_meeting(&m.id).unwrap();
    let after = f.store.quick_note(&mine).unwrap();
    assert_eq!(after.info.meeting_id, None);
    assert_eq!((after.doc, after.revision), (before.doc, before.revision));
    assert!(of(&m.id).is_empty());
    assert_eq!(of(&other.id), [theirs]);
}

#[test]
fn search_shows_the_line_that_matches() {
    let f = Fixture::new();
    let id = note(&f, "x");
    let picture = f
        .store
        .add_quick_note_picture(&id, &png(1, 1, b""))
        .unwrap();
    let content = [
        paragraph("Shopping"),
        paragraph("Milk  and 100% क\u{93c}र्ज"),
        paragraph("Bread"),
        node(&picture),
        paragraph("After the picture"),
    ];
    save(&f, &id, &content);
    let other = note(&f, "Newer");
    assert_eq!(list(&f), [other, id.clone()], "last changed first");
    let find = |words: &str| {
        let found = f.store.quick_notes(Some(words)).unwrap();
        assert!(found.iter().all(|n| n.id == id));
        found.into_iter().next().and_then(|n| n.excerpt)
    };
    let milk = Some("Milk and 100% क\u{93c}र्ज".to_owned());
    assert_eq!(find("MILK"), milk);
    assert_eq!(find("100% \u{958}र्ज"), milk);
    assert_eq!(find("after"), Some("After the picture".into()));
    assert!(find("milk and 100% क\u{93c}र्ज bread").is_some());
    assert_eq!(find("bulletList"), None);
    assert_eq!(f.store.quick_notes(Some("  ")).unwrap().len(), 2);
    assert_eq!(f.store.quick_notes(None).unwrap()[0].excerpt, None);
}

#[test]
fn files_stay_while_a_version_names_them() {
    let f = Fixture::new();
    let id = note(&f, "x");
    let data = png(2, 2, b"old");
    let old = f.store.add_quick_note_picture(&id, &data).unwrap();
    let file = f
        .store
        .add_quick_note_file(&id, "/tmp/Plan.md", b"plan".to_vec())
        .unwrap();
    let unused = f
        .store
        .add_quick_note_file(&id, "b.txt", b"b".to_vec())
        .unwrap();
    save(&f, &id, &[paragraph("with"), node(&old), node(&file)]);
    save_as(&f, &id, &[paragraph("without")], true);

    let f = f.reopen();
    let gone = f.store.quick_note_file(&id, id_of(&unused));
    assert_eq!(code(gone), ErrorCode::NotFound);
    let kept = f.store.quick_note_picture(&id, id_of(&old)).unwrap();
    assert_eq!(kept.data, data);
    let name = f.store.quick_note_file_name(&id, id_of(&file)).unwrap();
    assert_eq!(name, "Plan.md");
    f.store.restore_quick_note_version(&id, 1).unwrap();

    // Of this note alone.
    let other = note(&f, "other");
    let doc = document(&[node(&old)]);
    let taken = f.store.save_quick_note(&other, &doc, 1, false);
    assert_eq!(code(taken), ErrorCode::InvalidInput);
    let read = f.store.quick_note_file(&other, id_of(&file));
    assert_eq!(code(read), ErrorCode::NotFound);
    for _ in 1..20 {
        f.store
            .add_quick_note_file(&id, "a.txt", b"a".to_vec())
            .unwrap();
    }
    let error = f
        .store
        .add_quick_note_file(&id, "a.txt", b"a".to_vec())
        .unwrap_err();
    assert!(error.message.starts_with("A note can have up to 20"));
}

#[test]
fn the_desk_returns_and_closing_an_empty_note_removes_it() {
    let f = Fixture::new();
    assert_eq!(f.store.quick_desk().unwrap(), QuickDesk::default());
    let written = note(&f, "written");
    let empty = f.store.new_quick_note().unwrap();
    let desk = QuickDesk {
        open: vec![
            written.clone(),
            empty.clone(),
            "gone".into(),
            written.clone(),
        ],
        current: Some(empty.clone()),
        list_open: true,
        text_size: 9,
        large: Some((900, 0)),
        ..Default::default()
    };
    assert!(!f.store.save_quick_desk(&desk).unwrap());
    let f = f.reopen();
    let back = f.store.quick_desk().unwrap();
    assert_eq!(back.open, [written.clone(), empty.clone()]);
    assert_eq!(back.current, Some(empty));
    assert_eq!(
        (back.list_open, back.text_size, back.large),
        (true, 2, None)
    );

    let closed = QuickDesk::default();
    assert!(f.store.save_quick_desk(&closed).unwrap());
    assert_eq!(list(&f), from_ref(&written));
    let many = QuickDesk {
        open: vec![written; 13],
        ..closed
    };
    let refused = f.store.save_quick_desk(&many);
    assert_eq!(code(refused), ErrorCode::InvalidInput);

    // Left behind by a crash.
    f.store.new_quick_note().unwrap();
    assert_eq!(list(&f.reopen()).len(), 1);
}

/// Every row of every table, but for the quick notes. Without what the step
/// 012 adds, whose defaults are checked where it is.
fn everything(f: &Fixture) -> Vec<(String, String, Vec<String>)> {
    let db = f.sql();
    let mut tables = db
        .prepare(
            "SELECT name, sql FROM sqlite_master WHERE type = 'table'
             AND name NOT LIKE 'quick_%' AND name NOT LIKE 'sqlite_%'
             AND name NOT LIKE 'meaning_%'
             AND name NOT IN ('trash_clock', 'dictations', 'voice_keys', 'unwritten_parts',
             'live_words')
             ORDER BY name",
        )
        .unwrap();
    let tables: Vec<(String, String)> = tables
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let rows = |table: &str| {
        let mut all = db.prepare(&format!("SELECT * FROM {table}")).unwrap();
        let columns: Vec<usize> = (0..all.column_count())
            .filter(|i| !ADDED.contains(&(table, all.column_name(*i).unwrap())))
            .collect();
        let rows = all.query_map([], |r| {
            let values = columns
                .iter()
                .map(|i| r.get_ref(*i).map(|v| format!("{v:?}")));
            Ok(values.collect::<rusqlite::Result<Vec<_>>>()?.join("|"))
        });
        rows.unwrap().map(Result::unwrap).collect()
    };
    tables
        .into_iter()
        .map(|(name, sql)| {
            let rows = rows(&name);
            let changed = ADDED.iter().any(|(table, _)| *table == name);
            (name, if changed { String::new() } else { sql }, rows)
        })
        .collect()
}

/// What the steps 012 and 016 add to tables that were there before.
const ADDED: [(&str, &str); 6] = [
    ("folders", "icon"),
    ("folders", "color"),
    ("meetings", "trashed_at_ms"),
    ("meetings", "trashed_count_ms"),
    ("meeting_tracks", "part"),
    ("meeting_tracks", "erased"),
];

/// The steps after 010 only add tables and columns, so without those it is a
/// database as 0.3.0 left it.
#[test]
fn a_database_from_0_3_0_opens_unchanged() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 2);
    f.store.finish_audio(&m.id).unwrap();
    f.store
        .replace_transcript(
            &m.id,
            &speakers(1),
            &[segment(0, Some(0), "வணக்கம் Ravi")],
            &UsedModels::default(),
        )
        .unwrap();
    let picture = f.store.add_note_picture(&m.id, &png(2, 2, b"p")).unwrap();
    let file = f
        .store
        .add_note_file(&m.id, "a.txt", b"words".to_vec())
        .unwrap();
    let doc = document(&[paragraph("Mine"), node(&picture), node(&file)]);
    f.store.save_notes_document(&m.id, &doc).unwrap();
    f.sql()
        .execute_batch(&format!(
            r#"INSERT OR REPLACE INTO summaries (meeting_id, content, doc, revision)
                   VALUES ('{}', '{{"overview":"Hello"}}', '{{"type":"doc"}}', 4);
               PRAGMA foreign_keys = OFF;
               DROP TABLE live_words;
               DROP TABLE quick_note_texts; DROP TABLE quick_note_versions;
               DROP TABLE quick_note_pictures; DROP TABLE quick_note_files;
               DROP TABLE quick_notes; DROP TABLE quick_desk;
               DROP TRIGGER meaning_meeting; DROP TRIGGER meaning_title;
               DROP TRIGGER meaning_words; DROP TRIGGER meaning_added;
               DROP TRIGGER meaning_removed; DROP TRIGGER meaning_names;
               DROP TRIGGER meaning_summary; DROP TRIGGER meaning_summary_added;
               DROP TRIGGER meaning_summary_removed; DROP TRIGGER meaning_notes;
               DROP TRIGGER meaning_notes_removed;
               DROP TABLE meaning_vectors; DROP TABLE meaning_pieces;
               DROP TABLE meaning_meetings;
               DROP TABLE voice_keys; DROP TABLE trash_clock; DROP TABLE dictations; DROP INDEX meetings_trashed;
               DROP TABLE unwritten_parts;
               ALTER TABLE meeting_tracks DROP COLUMN part;
               ALTER TABLE meeting_tracks DROP COLUMN erased;
               ALTER TABLE meetings DROP COLUMN trashed_at_ms;
               ALTER TABLE meetings DROP COLUMN trashed_count_ms;
               ALTER TABLE folders DROP COLUMN icon;
               ALTER TABLE folders DROP COLUMN color;
               PRAGMA user_version = 10;"#,
            m.id
        ))
        .unwrap();
    let before = everything(&f);
    assert!(before.iter().any(|t| t.0 == "summaries" && t.2.len() == 1));

    let f = f.reopen();
    assert!(before == everything(&f), "something changed");
    assert_eq!(f.store.notes_document(&m.id).unwrap().doc, Some(doc));
    assert!(list(&f).is_empty());
    note(&f, "new");
    assert_eq!(list(&f).len(), 1);
}
