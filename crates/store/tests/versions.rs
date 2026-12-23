mod common;

use common::*;

fn seed(f: &Fixture) -> String {
    let (m, _) = f.meeting(1);
    let segments = [
        segment(0, Some(0), "Good morning everyone."),
        segment(2000, Some(1), "Thanks for joining."),
    ];
    f.store
        .replace_transcript(&m.id, &speakers(2), &segments)
        .unwrap();
    m.id
}

#[test]
fn versions_persist_across_reopen_and_restore_independently_of_undo() {
    let f = Fixture::new();
    let id = seed(&f);

    let initial = f.store.transcript(&id).unwrap();
    let seg_id = initial.segments[0].id.clone();
    let speaker_id = initial.speakers[1].id.clone();

    f.store.edit_segment(&seg_id, "Good morning team.").unwrap();
    f.store.rename_speaker(&speaker_id, "Anita").unwrap();

    // Reopen the encrypted database to simulate an app restart.
    let f = f.reopen();
    let versions = f.store.list_transcript_versions(&id).unwrap();
    assert_eq!(versions.len(), 3);
    assert_eq!(versions[0].label, "Renamed speaker");
    assert_eq!(versions[1].label, "Edited text");
    assert!(versions[2].is_original);
    assert_eq!(versions[2].label, "Original transcript");

    let original_id = versions[2].id.clone();
    let original = f.store.transcript_version(&id, &original_id).unwrap();
    assert_eq!(original.segments[0].text, "Good morning everyone.");
    assert_eq!(original.speakers[1].name, "Speaker 2");

    // Restoring original brings back text and speaker name, and appends a history entry.
    f.store
        .restore_transcript_version(&id, &original_id)
        .unwrap();
    let after_restore = f.store.transcript(&id).unwrap();
    assert_eq!(after_restore.segments[0].text, "Good morning everyone.");
    assert_eq!(after_restore.speakers[1].name, "Speaker 2");
    assert!(after_restore.can_undo);

    let after_versions = f.store.list_transcript_versions(&id).unwrap();
    assert_eq!(after_versions.len(), 4);
    assert_eq!(after_versions[0].label, "Restored original");

    // Undo reverses the restore without erasing version history.
    assert!(f.store.undo(&id).unwrap());
    let after_undo = f.store.transcript(&id).unwrap();
    assert_eq!(after_undo.segments[0].text, "Good morning team.");
    assert_eq!(after_undo.speakers[1].name, "Anita");
    assert_eq!(f.store.list_transcript_versions(&id).unwrap().len(), 4);

    // Re-transcribing starts a fresh history with the new original.
    f.store
        .replace_transcript(&id, &speakers(1), &[segment(0, Some(0), "Fresh take.")])
        .unwrap();
    let reset = f.store.list_transcript_versions(&id).unwrap();
    assert_eq!(reset.len(), 1);
    assert!(reset[0].is_original);
    let fresh = f.store.transcript_version(&id, &reset[0].id).unwrap();
    assert_eq!(fresh.segments[0].text, "Fresh take.");
}

#[test]
fn setting_flags_does_not_clutter_version_history() {
    let f = Fixture::new();
    let id = seed(&f);
    let seg_id = f.store.transcript(&id).unwrap().segments[0].id.clone();

    f.store.set_flag(&seg_id, true).unwrap();
    f.store.set_flag(&seg_id, false).unwrap();

    let versions = f.store.list_transcript_versions(&id).unwrap();
    assert_eq!(versions.len(), 1);
    assert!(versions[0].is_original);
}
