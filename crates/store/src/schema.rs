mod note_blocks;

use crate::error::{state, R};
use rusqlite::{Connection, TransactionBehavior};

/// SQL, and then a function for what SQL alone cannot do. Both run in one
/// transaction.
pub(crate) struct Migration {
    sql: &'static str,
    then: Option<fn(&Connection) -> R<()>>,
}

const fn sql(sql: &'static str) -> Migration {
    Migration { sql, then: None }
}

/// Applied in order; the database's `user_version` counts those done. Never
/// edit a released entry, only append.
pub(crate) const MIGRATIONS: &[Migration] = &[
    sql(include_str!("schema/001_initial.sql")),
    sql(include_str!("schema/002_folders.sql")),
    sql(include_str!("schema/003_versions.sql")),
    sql(include_str!("schema/004_version_models.sql")),
    sql(include_str!("schema/005_summaries.sql")),
    sql(include_str!("schema/006_notes.sql")),
    sql(include_str!("schema/007_summary_backlog.sql")),
    sql(include_str!("schema/008_assistant.sql")),
    Migration {
        sql: include_str!("schema/009_notes_document.sql"),
        then: Some(note_blocks::to_documents),
    },
    sql(include_str!("schema/010_summary_document.sql")),
    sql(include_str!("schema/011_quick_notes.sql")),
    sql(include_str!("schema/012_trash_and_folder_looks.sql")),
    sql(include_str!("schema/013_dictations.sql")),
    sql(include_str!("schema/014_meanings.sql")),
    sql(include_str!("schema/015_voice_keys.sql")),
    sql(include_str!("schema/016_parts.sql")),
    sql(include_str!("schema/017_live_words.sql")),
];

pub(crate) fn migrate(db: &mut Connection, migrations: &[Migration]) -> R<()> {
    let done: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if done > migrations.len() {
        return Err(
            state("This data was saved by a newer version of Meeting Desk.")
                .with_action("Update Meeting Desk to open it.")
                .into(),
        );
    }
    for (i, migration) in migrations.iter().enumerate().skip(done) {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(migration.sql)?;
        if let Some(then) = migration.then {
            then(&tx)?;
        }
        tx.pragma_update(None, "user_version", i + 1)?;
        tx.commit()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(db: &Connection) -> usize {
        db.pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn upgrades_keep_data_and_failures_roll_back() {
        let mut db = Connection::open_in_memory().unwrap();
        let one = || sql("CREATE TABLE a(x); INSERT INTO a VALUES(7);");
        let two = || sql("ALTER TABLE a ADD COLUMN y DEFAULT 3;");
        migrate(&mut db, &[one()]).unwrap();
        migrate(&mut db, &[one(), two()]).unwrap();
        migrate(&mut db, &[one(), two()]).unwrap();
        assert_eq!(version(&db), 2);
        assert_eq!(
            db.query_row("SELECT x + y FROM a", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            10
        );

        assert!(migrate(
            &mut db,
            &[one(), two(), sql("CREATE TABLE b(x); nonsense;")]
        )
        .is_err());
        assert_eq!(version(&db), 2);
        assert!(db.prepare("SELECT * FROM b").is_err());
        let fails = Migration {
            sql: "CREATE TABLE b(x);",
            then: Some(|_| Err(state("No.").into())),
        };
        assert!(migrate(&mut db, &[one(), two(), fails]).is_err());
        assert_eq!(version(&db), 2);
        assert!(db.prepare("SELECT * FROM b").is_err());
        // Two steps applied but only one known: this is an older application.
        assert!(migrate(&mut db, &[one()]).is_err());
    }

    #[test]
    fn meetings_from_before_folders_are_untouched() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..1]).unwrap();
        db.execute_batch(
            "INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery)
             VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable');",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let row = db
            .query_row(
                "SELECT title, created_at_ms, folder_id FROM meetings",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, ("Board".to_owned(), 5, None::<String>));
    }

    #[test]
    fn versions_from_before_learn_their_models() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..3]).unwrap();
        db.execute_batch(
            r#"INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery, speech_model)
               VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable', 'large');
               INSERT INTO transcript_versions (meeting_id, at_ms, label, is_original, snapshot)
               VALUES ('m', 5, 'Original transcript', 1, '{"speakers":[],"segments":[]}');"#,
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let snapshot: String = db
            .query_row("SELECT snapshot FROM transcript_versions", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            snapshot,
            r#"{"speakers":[],"segments":[],"speech_model":"large","speaker_model":null}"#
        );
    }

    #[test]
    fn only_titles_the_app_gave_may_be_replaced() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, &MIGRATIONS[..4]).unwrap();
        // (title, imported file, given by the app)
        let titles = [
            ("Monday meeting, 22 Dec, 10:30 AM", None, true),
            ("Friday meeting, Dec 5, 9:05\u{202f}PM", None, true),
            ("Sunday meeting, 5 Dec, 14:05", None, true),
            ("Tuesday meeting, 5 Dec, 9:05 p.m.", None, true),
            ("Untitled meeting", None, true),
            ("board call", Some("board call.wav"), true),
            ("v1.2 review", Some("v1.2 review.m4a"), true),
            ("Board", Some("board call.wav"), false),
            ("v1", Some("v1.2 review.m4a"), false),
            ("Board", None, false),
            ("Budget meeting, 22 Dec, 10:30 AM", None, false),
            ("Monday meeting, 22 Dec, 10:30 AM with Ravi", None, false),
            ("Monday meeting, planning", None, false),
            ("Monday meeting", None, false),
        ];
        for (id, (title, file, _)) in titles.iter().enumerate() {
            let origin = file.map_or("recorded", |_| "imported");
            db.execute(
                "INSERT INTO meetings (id, title, title_search, origin, source_name, created_at_ms, status, recovery)
                 VALUES (?1, ?2, '', ?3, ?4, 5, 'ready', 'recoverable')",
                (id.to_string(), title, origin, file),
            )
            .unwrap();
        }
        migrate(&mut db, MIGRATIONS).unwrap();
        for (id, (title, _, ours)) in titles.iter().enumerate() {
            let source: String = db
                .query_row(
                    "SELECT title_source FROM meetings WHERE id = ?1",
                    [id.to_string()],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(source, if *ours { "default" } else { "person" }, "{title}");
        }
    }

    #[test]
    fn notes_from_before_become_documents() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..7]).unwrap();
        db.execute_batch(
            "INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery)
             VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable'),
                    ('n', 'Other', 'other', 'recorded', 5, 'ready', 'recoverable');
             INSERT INTO note_pictures VALUES ('p', 'm', 'image/png', 3, 2, x'00');
             INSERT INTO note_blocks (meeting_id, position, text, text_search, picture_id) VALUES
                 ('m', 0, 'Ask Ravi' || char(10) || '- one', 'ask ravi - one', NULL),
                 ('m', 2, NULL, NULL, 'p'),
                 ('m', 3, 'After', 'after', NULL);",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let doc: String = db
            .query_row("SELECT doc FROM notes WHERE meeting_id = 'm'", [], |r| {
                r.get(0)
            })
            .unwrap();
        let doc: serde_json::Value = serde_json::from_str(&doc).unwrap();
        let kinds: Vec<&str> = doc["content"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["type"].as_str().unwrap())
            .collect();
        assert_eq!(kinds, ["paragraph", "bulletList", "picture", "paragraph"]);
        assert_eq!(doc["content"][2]["attrs"]["width"], 3);
        let texts: Vec<(String, String)> = db
            .prepare("SELECT text, text_search FROM note_texts ORDER BY position")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<rusqlite::Result<_>>()
            .unwrap();
        let texts: Vec<(&str, &str)> = texts.iter().map(|(a, b)| (&**a, &**b)).collect();
        assert_eq!(
            texts,
            [("Ask Ravi\none", "ask ravi one"), ("After", "after")]
        );
        let count = |table: &str| {
            let sql = format!("SELECT count(*) FROM {table}");
            db.query_row(&sql, [], |r| r.get::<_, i64>(0))
        };
        assert_eq!(count("notes").unwrap(), 1);
        assert_eq!(count("note_pictures").unwrap(), 1);
        assert!(count("note_blocks").is_err());
    }

    #[test]
    fn transcripts_and_summaries_from_before_stay_as_they_were() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..7]).unwrap();
        db.execute_batch(
            r#"INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery)
               VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable');
               INSERT INTO transcript_segments
                   (id, meeting_id, position, track_index, start_ms, end_ms, text, text_search, review)
               VALUES ('s', 'm', 0, 0, 10, 20, 'வணக்கம் Ravi', 'வணக்கம் ravi', '[]');
               INSERT INTO summaries (meeting_id, content) VALUES ('m', '{"overview":"Hello"}');"#,
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let words: String = db
            .query_row("SELECT text FROM transcript_segments", [], |r| r.get(0))
            .unwrap();
        assert_eq!(words, "வணக்கம் Ravi");
        let summary: (String, bool, Option<String>) = db
            .query_row("SELECT content, outdated, doc FROM summaries", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(summary, (r#"{"overview":"Hello"}"#.into(), false, None));
    }

    #[test]
    fn meetings_and_folders_from_before_the_trash_stay_as_they_were() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..11]).unwrap();
        db.execute_batch(
            "INSERT INTO folders (id, name, name_key, created_at_ms) VALUES ('f', 'Risk', 'risk', 4);
             INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery, folder_id)
             VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable', 'f');
             INSERT INTO quick_notes (id, title, revision, created_at_ms, updated_at_ms, meeting_id)
             VALUES ('n', 'Note', 1, 5, 5, 'm');",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let meeting = db
            .query_row(
                "SELECT m.title, m.folder_id, m.trashed_at_ms, m.trashed_count_ms, n.meeting_id
                 FROM meetings m JOIN quick_notes n",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .unwrap();
        let text = str::to_owned;
        let none = None::<i64>;
        assert_eq!(meeting, (text("Board"), text("f"), none, none, text("m")));
        let folder = db
            .query_row("SELECT name, icon, color FROM folders", [], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .unwrap();
        assert_eq!(folder, (text("Risk"), text("folder"), text("gray")));
    }

    #[test]
    fn meetings_from_before_the_index_wait_for_it() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..13]).unwrap();
        db.execute_batch(
            "INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery)
             VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable');
             INSERT INTO transcript_segments
                 (id, meeting_id, position, track_index, start_ms, end_ms, text, text_search, review)
             VALUES ('s', 'm', 0, 0, 10, 20, 'Hello', 'hello', '[]');",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let state = |db: &Connection| -> (String, i64, Option<i64>) {
            let sql = "SELECT meeting_id, revision, indexed FROM meaning_meetings";
            db.query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap()
        };
        assert_eq!(state(&db), ("m".into(), 1, None));
        db.execute("UPDATE transcript_segments SET text = 'Bye'", [])
            .unwrap();
        assert_eq!(state(&db).1, 2);
        // What goes with the meeting does not trip over the triggers.
        db.execute("DELETE FROM meetings", []).unwrap();
        let left: i64 = db
            .query_row("SELECT count(*) FROM meaning_meetings", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    /// A meeting as version 15 left it: recorded, finished and transcribed,
    /// with a saved version and an edit that can be undone.
    const BEFORE_PARTS: &str = r#"
        INSERT INTO meetings (id, title, title_search, origin, created_at_ms, duration_ms, status,
            recovery, speech_model)
        VALUES ('m', 'Board', 'board', 'recorded', 5, 20000, 'needs_review', 'recoverable', 'small');
        INSERT INTO meeting_tracks (id, meeting_id, track_index, label, writer_used, expected_blocks)
        VALUES ('t0', 'm', 0, 'Mic', 1, 2), ('t1', 'm', 1, 'Computer sound', 1, 1);
        INSERT INTO audio_keys VALUES ('m', x'0102');
        INSERT INTO audio_chunks (meeting_id, track_index, seq, start_us, end_us, samples,
            gap_before, bytes)
        VALUES ('m', 0, 0, 0, 10000000, 160000, 0, 320076),
               ('m', 0, 1, 10000000, 20000000, 160000, 0, 320076),
               ('m', 1, 0, 0, 10000000, 160000, 0, 320076);
        INSERT INTO speakers (id, meeting_id, name, color) VALUES ('p', 'm', 'Ana', 0);
        INSERT INTO transcript_segments (id, meeting_id, position, track_index, start_ms, end_ms,
            speaker_id, original_speaker_id, text, text_search, edited, review)
        VALUES ('s', 'm', 0, 1, 10, 20, 'p', 'p', 'Hello', 'hello', 1, '[]');
        INSERT INTO transcript_versions (meeting_id, at_ms, label, is_original, snapshot)
        VALUES ('m', 5, 'Original transcript', 1,
                '{"speakers":[],"segments":[],"speech_model":"small","speaker_model":null}');
        INSERT INTO transcript_revisions (meeting_id, at_ms, before) VALUES ('m', 6, '{}');
        INSERT INTO processing_jobs (id, meeting_id, state, position, created_at_ms)
        VALUES ('j', 'm', 'completed', 1, 5);"#;

    /// Everything a person could lose, read the same way before and after.
    fn held(db: &Connection) -> Vec<String> {
        [
            "SELECT group_concat(id || title || status || duration_ms || audio_state
                 || recovery || speech_model, ';') FROM meetings",
            "SELECT group_concat(id || track_index || label || writer_used || expected_blocks, ';')
             FROM (SELECT * FROM meeting_tracks ORDER BY track_index)",
            "SELECT hex(wrapped) FROM audio_keys",
            "SELECT group_concat(track_index || '-' || seq || '-' || start_us || '-' || end_us
                 || '-' || bytes || '-' || damaged, ';')
             FROM (SELECT * FROM audio_chunks ORDER BY track_index, seq)",
            "SELECT group_concat(id || track_index || speaker_id || text || edited, ';')
             FROM transcript_segments",
            "SELECT group_concat(id || name || color, ';') FROM speakers",
            "SELECT group_concat(label || snapshot, ';') FROM transcript_versions",
            "SELECT group_concat(id || before, ';') FROM transcript_revisions",
            "SELECT group_concat(id || state, ';') FROM processing_jobs",
        ]
        .iter()
        .map(|sql| db.query_row(sql, [], |r| r.get(0)).unwrap())
        .collect()
    }

    #[test]
    fn meetings_from_before_parts_are_one_part_with_all_their_audio() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..15]).unwrap();
        db.execute_batch(BEFORE_PARTS).unwrap();
        let before = held(&db);
        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(held(&db), before);
        let tracks: (i64, i64, i64) = db
            .query_row(
                "SELECT count(*), sum(part), sum(erased) FROM meeting_tracks",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(tracks, (2, 0, 0), "one part, nothing erased");
        let waiting: i64 = db
            .query_row("SELECT count(*) FROM unwritten_parts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(waiting, 0, "no meeting waits for words it already has");
        // What goes with the meeting does not stay behind.
        db.execute_batch(
            "INSERT INTO unwritten_parts VALUES ('m', 1, 'ready', 20000);
             DELETE FROM meetings;",
        )
        .unwrap();
        let left: i64 = db
            .query_row("SELECT count(*) FROM unwritten_parts", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
    }

    #[test]
    fn an_upgrade_to_parts_that_stops_halfway_loses_nothing() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..15]).unwrap();
        db.execute_batch(BEFORE_PARTS).unwrap();
        let before = held(&db);
        // Every statement of the step ran, and then it could not finish.
        let cut_off = Migration {
            sql: MIGRATIONS[15].sql,
            then: Some(|db| {
                db.execute("UPDATE meeting_tracks SET erased = 1, part = 4", [])?;
                Err(state("The disk is full.").into())
            }),
        };
        let mut steps: Vec<Migration> = MIGRATIONS[..15]
            .iter()
            .map(|m| Migration {
                sql: m.sql,
                then: m.then,
            })
            .collect();
        steps.push(cut_off);
        assert!(migrate(&mut db, &steps).is_err());
        assert_eq!(version(&db), 15, "still the version before");
        assert_eq!(held(&db), before);
        assert!(db.prepare("SELECT part FROM meeting_tracks").is_err());
        assert!(db.prepare("SELECT * FROM unwritten_parts").is_err());
        // The next start does the whole step.
        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len());
        assert_eq!(held(&db), before);
        let erased: i64 = db
            .query_row(
                "SELECT sum(erased) + sum(part) FROM meeting_tracks",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(erased, 0);
    }

    #[test]
    fn current_schema_applies() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len());
    }
}
