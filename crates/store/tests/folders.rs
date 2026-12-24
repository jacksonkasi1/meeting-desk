//! Folders, and the overview shown without opening a meeting.

mod common;

use common::*;
use md_types::*;

#[test]
fn folders_group_meetings_and_deleting_one_keeps_them() {
    let f = Fixture::new();
    let (a, _) = f.meeting(1);
    let (b, _) = f.meeting(1);
    assert_eq!(a.folder_id, None);
    let sales = f.store.create_folder("  Sales   team ").unwrap();
    let board = f.store.create_folder("Board").unwrap();
    assert_eq!(
        (sales.name.as_str(), sales.meeting_count),
        ("Sales team", 0)
    );

    let moved = f.store.set_meeting_folder(&a.id, Some(&sales.id)).unwrap();
    assert_eq!(moved.folder_id.as_ref(), Some(&sales.id));
    let listed = f.store.folders().unwrap();
    let shown: Vec<_> = listed
        .iter()
        .map(|x| (x.name.as_str(), x.meeting_count))
        .collect();
    assert_eq!(shown, [("Board", 0), ("Sales team", 1)]);

    let in_folder = |id: Option<&String>| {
        let query = MeetingQuery {
            folder_id: id.cloned(),
            ..Default::default()
        };
        let mut ids: Vec<_> = f
            .store
            .list_meetings(&query)
            .unwrap()
            .into_iter()
            .map(|i| i.meeting.id)
            .collect();
        ids.sort();
        ids
    };
    let mut both = vec![a.id.clone(), b.id.clone()];
    both.sort();
    assert_eq!(in_folder(Some(&sales.id)), std::slice::from_ref(&a.id));
    assert!(in_folder(Some(&board.id)).is_empty());
    assert_eq!(in_folder(None), both);

    f.store.delete_folder(&sales.id).unwrap();
    assert_eq!(f.store.meeting(&a.id).unwrap().folder_id, None);
    assert_eq!(in_folder(None), both);

    f.store.set_meeting_folder(&b.id, Some(&board.id)).unwrap();
    f.store.delete_meeting(&b.id).unwrap();
    assert_eq!(f.store.folders().unwrap()[0].meeting_count, 0);

    // Kept over a restart, and out of the folder again on request.
    f.store.set_meeting_folder(&a.id, Some(&board.id)).unwrap();
    let f = f.reopen();
    assert_eq!(f.store.folders().unwrap()[0].meeting_count, 1);
    let out = f.store.set_meeting_folder(&a.id, None).unwrap();
    assert_eq!(out.folder_id, None);
}

#[test]
fn folder_names_are_checked() {
    let f = Fixture::new();
    let board = f.store.create_folder("Board").unwrap();
    for bad in ["", "  \n", "\u{200b}", "a\u{0}b", &"x".repeat(81)] {
        assert_eq!(code(f.store.create_folder(bad)), ErrorCode::InvalidInput);
        assert_eq!(
            code(f.store.rename_folder(&board.id, bad)),
            ErrorCode::InvalidInput
        );
    }
    f.store.create_folder(&"x".repeat(80)).unwrap();
    assert_eq!(
        code(f.store.create_folder(" bOARD ")),
        ErrorCode::InvalidState
    );
    let other = f.store.create_folder("वित्त").unwrap();
    assert_eq!(
        code(f.store.rename_folder(&other.id, "board")),
        ErrorCode::InvalidState
    );
    // Its own name in another case is fine.
    f.store.rename_folder(&board.id, "BOARD").unwrap();
    assert!(f.store.folders().unwrap().iter().any(|x| x.name == "BOARD"));

    let (m, _) = f.meeting(1);
    for gone in [
        code(f.store.rename_folder("nope", "New")),
        code(f.store.delete_folder("nope")),
        code(f.store.set_meeting_folder(&m.id, Some("nope"))),
        code(f.store.set_meeting_folder("nope", Some(&board.id))),
    ] {
        assert_eq!(gone, ErrorCode::NotFound);
    }
}

#[test]
fn an_overview_tells_who_spoke_and_where_the_audio_is() {
    let f = Fixture::new();
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 3);
    f.store.finish_audio(&m.id).unwrap();
    let before = f.store.meeting_overview(&m.id).unwrap();
    assert!(before.opening.is_empty() && before.speakers.is_empty());

    let long = "வணக்கம் everyone ".repeat(40);
    f.store
        .replace_transcript(
            &m.id,
            &speakers(3),
            &[
                segment(0, Some(0), "Good  morning."),
                segment(2000, Some(1), &long),
            ],
            &UsedModels::default(),
        )
        .unwrap();
    let o = f.store.meeting_overview(&m.id).unwrap();
    assert_eq!(o.speakers, ["Speaker 1", "Speaker 2"], "only who spoke");
    assert!(o.opening.starts_with("Good morning. வணக்கம் everyone"));
    assert!(o.opening.ends_with('…') && o.opening.chars().count() <= 301);
    assert!(o.audio_available);
    let dir = f.store.audio_dir().join(&m.id);
    assert_eq!(o.audio_path.as_deref(), dir.to_str());
    let on_disk: u64 = files_under(&dir)
        .iter()
        .map(|p| p.metadata().unwrap().len())
        .sum();
    assert_eq!(o.audio_bytes, on_disk);

    f.store.dispose_audio(&m.id).unwrap();
    let o = f.store.meeting_overview(&m.id).unwrap();
    assert_eq!((o.audio_bytes, o.audio_available), (0, false));
    assert_eq!(o.audio_path, None);
    assert!(!o.opening.is_empty());
    assert_eq!(code(f.store.audio_folder(&m.id)), ErrorCode::AudioDisposed);
    assert_eq!(
        code(f.store.audio_folder("../elsewhere")),
        ErrorCode::NotFound
    );
}

#[test]
fn a_folder_keeps_the_look_a_person_gave_it() {
    let f = Fixture::new();
    let id = f.store.create_folder("Board").unwrap().id;
    let look = |f: &Fixture| {
        let folder = f.store.folders().unwrap().remove(0);
        (folder.icon, folder.color)
    };
    assert_eq!(look(&f), (FolderIcon::Folder, FolderColor::Gray));
    f.store
        .set_folder_look(&id, FolderIcon::Rocket, FolderColor::Teal)
        .unwrap();
    f.store.rename_folder(&id, "Launch").unwrap();
    let f = f.reopen();
    assert_eq!(look(&f), (FolderIcon::Rocket, FolderColor::Teal));
    let gone = f
        .store
        .set_folder_look("nope", FolderIcon::Star, FolderColor::Red);
    assert_eq!(code(gone), ErrorCode::NotFound);
    // Other names cannot even be asked for.
    assert!(serde_json::from_str::<FolderIcon>("\"skull\"").is_err());
    assert!(serde_json::from_str::<FolderColor>("\"#fff\"").is_err());
}
