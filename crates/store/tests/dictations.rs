//! The history of dictations: found again, and gone when its time has come.

mod common;

use common::*;
use md_types::*;

const DAY: i64 = 86_400_000;

fn texts(f: &Fixture, query: Option<&str>) -> Vec<String> {
    let all = f.store.dictations(query).unwrap();
    all.into_iter().map(|d| d.text).collect()
}

#[test]
fn dictations_are_found_by_both_texts() {
    let f = Fixture::new();
    let add = |text, spoken, app| f.store.add_dictation(text, spoken, app, 5).unwrap();
    add("The train leaves.", "um the train leave", Some("Mail"));
    add("வணக்கம் Ravi", "வணக்கம் Ravi", None);
    assert_eq!(texts(&f, None), ["வணக்கம் Ravi", "The train leaves."]);
    assert_eq!(texts(&f, Some(" TRAIN  leaves")), ["The train leaves."]);
    assert_eq!(texts(&f, Some("um the")), ["The train leaves."]);
    assert_eq!(texts(&f, Some("ravi")).len(), 1);
    assert!(texts(&f, Some("100%")).is_empty());
    let all = f.store.dictations(None).unwrap();
    assert_eq!(
        (all[0].spoken.as_deref(), all[0].app.as_deref()),
        (None, None)
    );
    assert_eq!(all[1].spoken.as_deref(), Some("um the train leave"));
    assert_eq!(all[1].app.as_deref(), Some("Mail"));

    f.store.delete_dictation(all[0].id).unwrap();
    let again = f.store.delete_dictation(all[0].id).unwrap_err();
    assert_eq!(again.code, ErrorCode::NotFound);
    let f = f.reopen();
    assert_eq!(texts(&f, None), ["The train leaves."]);
    f.store.clear_dictations().unwrap();
    assert!(texts(&f, None).is_empty());
}

#[test]
fn only_the_latest_are_kept_and_not_for_long() {
    let f = Fixture::new();
    for n in 0..505 {
        let text = format!("n{n}");
        f.store
            .add_dictation(&text, &text, None, n * DAY / 100)
            .unwrap();
    }
    let all = texts(&f, None);
    assert_eq!((all.len(), &*all[0], &*all[499]), (500, "n504", "n5"));

    // The last one was said on the fifth day.
    let expire = |now, days| f.store.expire_dictations(now, days).unwrap();
    assert!(!expire(30 * DAY, None));
    assert!(expire(31 * DAY, Some(900)), "never longer than a month");
    assert_eq!(texts(&f, None).last().unwrap(), "n101");
    assert!(expire(6 * DAY, Some(2)), "and as short as transcripts");
    assert_eq!(texts(&f, None).last().unwrap(), "n401");
}

#[test]
fn nothing_of_them_is_readable_in_the_files() {
    let f = Fixture::new();
    f.store
        .add_dictation("zebrafinch", "zebrafinch um", Some("zebrafinch"), 5)
        .unwrap();
    for file in std::fs::read_dir(f.data()).unwrap() {
        let file = file.unwrap().path();
        if file.is_file() {
            let bytes = std::fs::read(&file).unwrap();
            assert!(!bytes.windows(10).any(|w| w == b"zebrafinch"));
        }
    }
    let shown = format!("{:?}", f.store.dictations(None).unwrap());
    assert!(!shown.contains("zebrafinch"));
}

#[test]
fn the_newest_one_is_there_after_the_app_was_opened_again() {
    let f = Fixture::new();
    assert!(f.store.last_dictation().unwrap().is_none());
    f.store.add_dictation("First.", "First.", None, 5).unwrap();
    let improved = "Second, as it was typed.";
    let add = f
        .store
        .add_dictation(improved, "uh second", Some("Mail"), 6);
    add.unwrap();
    let f = f.reopen();
    let last = f.store.last_dictation().unwrap().unwrap();
    assert_eq!(last.text, improved);
    f.store.delete_dictation(last.id).unwrap();
    assert_eq!(f.store.last_dictation().unwrap().unwrap().text, "First.");
    f.store.clear_dictations().unwrap();
    assert!(f.store.last_dictation().unwrap().is_none());
}

/// What an earlier version left in the database.
fn saved_before(f: &Fixture, settings: &str) {
    let sql = "INSERT INTO application_settings (key, value) VALUES ('settings', ?1)
         ON CONFLICT (key) DO UPDATE SET value = excluded.value";
    f.sql().execute(sql, [settings]).unwrap();
}

#[test]
fn a_new_person_keeps_a_history_and_one_from_before_is_asked() {
    let f = Fixture::new();
    assert!(f.store.settings().unwrap().dictation_history);

    saved_before(&f, r#"{"autoTitle":false,"dictationHistory":false}"#);
    let old = f.store.settings().unwrap();
    assert!(!old.dictation_history && !old.auto_title);
    // Any other change leaves it off.
    let changed = f.store.change_settings(|s| s.auto_title = true).unwrap();
    assert!(!changed.dictation_history);
    assert!(!f.reopen().store.settings().unwrap().dictation_history);
}

#[test]
fn the_key_for_pasting_is_given_once_and_stays_away_when_removed() {
    let f = Fixture::new();
    let key = FloatingSettings::default().paste_last;
    assert!(key.is_some());
    saved_before(&f, r#"{"floating":{"show":true,"pasteLast":null}}"#);
    assert_eq!(f.store.settings().unwrap().floating.paste_last, key);

    let removed = f.store.change_settings(|s| s.floating.paste_last = None);
    assert_eq!(removed.unwrap().floating.paste_last, None);
    let f = f.reopen();
    assert_eq!(f.store.settings().unwrap().floating.paste_last, None);

    let taken = r#"{"floating":{"pasteLast":null,
        "quickNotes":{"kind":"keys","modifiers":["option"],"code":9}}}"#;
    saved_before(&f, taken);
    let floating = f.store.settings().unwrap().floating;
    assert_eq!((floating.paste_last, floating.quick_notes), (None, key));
}
