use crate::error::{state, R};
use rusqlite::{Connection, TransactionBehavior};

/// Applied in order; the database's `user_version` counts those done. Never
/// edit a released entry, only append.
pub(crate) const MIGRATIONS: &[&str] = &[
    include_str!("schema/001_initial.sql"),
    include_str!("schema/002_folders.sql"),
    include_str!("schema/003_versions.sql"),
    include_str!("schema/004_version_models.sql"),
    include_str!("schema/005_summaries.sql"),
    include_str!("schema/006_notes.sql"),
    include_str!("schema/007_summary_backlog.sql"),
];

pub(crate) fn migrate(db: &mut Connection, migrations: &[&str]) -> R<()> {
    let done: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    if done > migrations.len() {
        return Err(
            state("This data was saved by a newer version of Meeting Desk.")
                .with_action("Update Meeting Desk to open it.")
                .into(),
        );
    }
    for (i, sql) in migrations.iter().enumerate().skip(done) {
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        tx.execute_batch(sql)?;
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
        let one = "CREATE TABLE a(x); INSERT INTO a VALUES(7);";
        let two = "ALTER TABLE a ADD COLUMN y DEFAULT 3;";
        migrate(&mut db, &[one]).unwrap();
        migrate(&mut db, &[one, two]).unwrap();
        migrate(&mut db, &[one, two]).unwrap();
        assert_eq!(version(&db), 2);
        assert_eq!(
            db.query_row("SELECT x + y FROM a", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            10
        );

        assert!(migrate(&mut db, &[one, two, "CREATE TABLE b(x); nonsense;"]).is_err());
        assert_eq!(version(&db), 2);
        assert!(db.prepare("SELECT * FROM b").is_err());
        // Two steps applied but only one known: this is an older application.
        assert!(migrate(&mut db, &[one]).is_err());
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
    fn meetings_from_before_notes_can_have_some() {
        let mut db = Connection::open_in_memory().unwrap();
        db.pragma_update(None, "foreign_keys", true).unwrap();
        migrate(&mut db, &MIGRATIONS[..5]).unwrap();
        db.execute_batch(
            "INSERT INTO meetings (id, title, title_search, origin, created_at_ms, status, recovery)
             VALUES ('m', 'Board', 'board', 'recorded', 5, 'ready', 'recoverable');",
        )
        .unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        let add = "INSERT INTO note_blocks (meeting_id, position, text, text_search, picture_id)";
        db.execute(&format!("{add} VALUES ('m', 0, 'Hi', 'hi', NULL)"), [])
            .unwrap();
        // Neither text nor picture, and a picture that does not exist.
        for bad in ["NULL, NULL, NULL", "NULL, NULL, 'p'"] {
            assert!(db
                .execute(&format!("{add} VALUES ('m', 1, {bad})"), [])
                .is_err());
        }
    }

    #[test]
    fn current_schema_applies() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&mut db, MIGRATIONS).unwrap();
        assert_eq!(version(&db), MIGRATIONS.len());
    }
}
