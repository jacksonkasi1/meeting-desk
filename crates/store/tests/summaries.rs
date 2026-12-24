//! Summaries, titles and changes to many meetings at once.

mod common;

use common::*;
use md_store::*;
use md_types::*;

fn transcribed(f: &Fixture, words: &str) -> String {
    let (m, _) = f.meeting(1);
    f.store
        .replace_transcript(
            &m.id,
            &speakers(2),
            &[
                segment(0, Some(0), words),
                segment(1000, Some(1), "Agreed."),
            ],
            &UsedModels::default(),
        )
        .unwrap();
    f.store
        .set_meeting_status(&m.id, MeetingStatus::Ready)
        .unwrap();
    m.id
}

fn summary(overview: &str) -> Summary {
    Summary {
        overview: overview.into(),
        key_points: vec!["A point".into()],
        decisions: vec![],
        actions: vec![ActionItem {
            text: "Send the plan".into(),
            owner: Some("Speaker 1".into()),
        }],
        at_ms: 7,
        model: used("writer"),
        outdated: false,
    }
}

fn write(f: &Fixture, id: &str, title: Option<&str>) -> SavedSummary {
    f.store.queue_summary(id, false).unwrap();
    let read = f.store.transcript(id).unwrap();
    f.store
        .save_summary(&read, &summary("They agreed."), title, true)
        .unwrap()
}

fn outdated(f: &Fixture, id: &str) -> bool {
    f.store.summary(id).unwrap().summary.unwrap().outdated
}

fn title(f: &Fixture, id: &str) -> String {
    f.store.meeting(id).unwrap().title
}

fn change(id: &str, title: Option<&str>, folder: Option<&str>) -> LibraryChange {
    LibraryChange {
        meeting_id: id.into(),
        current_title: "Quarterly review".into(),
        current_folder: None,
        new_title: title.map(Into::into),
        new_folder: folder.map(Into::into),
    }
}

fn plan(changes: &[LibraryChange]) -> LibraryPlan {
    LibraryPlan {
        changes: changes.to_vec(),
    }
}

#[test]
fn a_summary_survives_a_restart_and_goes_with_its_meeting() {
    let f = Fixture::new();
    let id = transcribed(&f, "We start in May.");
    assert_eq!(write(&f, &id, None), SavedSummary::Kept { titled: false });
    f.store.queue_summary(&id, true).unwrap();

    let f = f.reopen();
    let saved = f.store.summary(&id).unwrap();
    assert!(matches!(saved.state, SummaryState::Waiting));
    // The earlier one stays readable while a new one waits.
    assert_eq!(saved.summary, Some(summary("They agreed.")));

    f.store.delete_meeting(&id).unwrap();
    assert_eq!(code(f.store.summary(&id)), ErrorCode::NotFound);
    assert_eq!(f.count("SELECT count(*) FROM summaries"), 0);
}

#[test]
fn only_changed_words_or_names_make_a_summary_outdated() {
    let f = Fixture::new();
    let id = transcribed(&f, "We start in May.");
    let t = f.store.transcript(&id).unwrap();
    let passage = &t.segments[0].id;
    let changes: [&dyn Fn(); 4] = [
        &|| drop(f.store.edit_segment(passage, "We start in June.").unwrap()),
        &|| drop(f.store.reassign_segment(passage, None).unwrap()),
        &|| drop(f.store.rename_speaker(&t.speakers[0].id, "Asha").unwrap()),
        &|| {
            f.store
                .replace_transcript(
                    &id,
                    &speakers(1),
                    &[segment(0, Some(0), "New words.")],
                    &UsedModels::default(),
                )
                .unwrap()
        },
    ];
    f.store.set_flag(passage, true).unwrap();
    for change in changes {
        write(&f, &id, None);
        assert!(!outdated(&f, &id));
        if f.store.segment(passage).is_ok() {
            f.store.set_flag(passage, false).unwrap();
            f.store.set_flag(passage, true).unwrap();
        }
        assert!(!outdated(&f, &id), "a flag changes no words");
        change();
        assert!(outdated(&f, &id));
    }
}

#[test]
fn an_edit_while_the_summary_is_written_makes_it_outdated() {
    let f = Fixture::new();
    let id = transcribed(&f, "We start in May.");
    f.store.queue_summary(&id, true).unwrap();
    let read = f.store.transcript(&id).unwrap();
    f.store.edit_segment(&read.segments[0].id, "No.").unwrap();
    f.store
        .save_summary(&read, &summary("x"), None, true)
        .unwrap();
    assert!(outdated(&f, &id));
}

#[test]
fn waiting_failing_and_giving_up() {
    let f = Fixture::new();
    let ids: Vec<_> = (0..3).map(|_| transcribed(&f, "Words.")).collect();
    for id in &ids {
        f.store.queue_summary(id, false).unwrap();
    }
    f.store.queue_summary(&ids[0], false).unwrap();
    let next = |f: &Fixture| f.store.next_summary().unwrap();
    assert_eq!(next(&f).unwrap().meeting_id, ids[0]);
    f.store.queue_summary(&ids[2], true).unwrap();
    let first = next(&f).unwrap();
    assert_eq!((&first.meeting_id, first.asked), (&ids[2], true));

    let error = AppError::internal("It did not work.");
    f.store.fail_summary(&ids[2], &error).unwrap();
    let state = f.store.summary(&ids[2]).unwrap().state;
    assert!(matches!(state, SummaryState::Failed { error } if error.message == "It did not work."));
    // An old wish of a person's does not cling to later automatic work.
    f.store.queue_summary(&ids[2], false).unwrap();
    assert_eq!(next(&f).unwrap().meeting_id, ids[0]);

    f.store.drop_summary_request(&ids[0]).unwrap();
    let read = f.store.transcript(&ids[0]).unwrap();
    let late = f
        .store
        .save_summary(&read, &summary("late"), Some("Late title"), true);
    assert_eq!(late.unwrap(), SavedSummary::Dropped);
    assert_eq!(title(&f, &ids[0]), "Quarterly review");
    assert!(f.store.summary(&ids[0]).unwrap().summary.is_none());
}

#[test]
fn a_person_s_title_is_never_replaced() {
    let f = Fixture::new();
    let id = transcribed(&f, "Words.");
    let saved = write(&f, &id, Some("Plan for the new office"));
    assert_eq!(saved, SavedSummary::Kept { titled: true });
    assert_eq!(title(&f, &id), "Plan for the new office");
    write(&f, &id, Some("Office plan and budget"));
    assert_eq!(title(&f, &id), "Office plan and budget");

    f.store.rename_meeting(&id, "Mine").unwrap();
    let saved = write(&f, &id, Some("Something else entirely"));
    assert_eq!(saved, SavedSummary::Kept { titled: false });
    assert_eq!(title(&f, &id), "Mine");
}

#[test]
fn a_plan_is_applied_whole_or_not_at_all() {
    let f = Fixture::new();
    let (a, b) = (transcribed(&f, "Words."), transcribed(&f, "Words."));
    let work = f.store.create_folder("Work").unwrap();
    let bad = plan(&[
        change(&a, Some("New title"), Some("Clients")),
        change(&b, Some("   "), None),
    ]);
    assert_eq!(
        code(f.store.apply_library_plan(&bad)),
        ErrorCode::InvalidInput
    );
    assert_eq!(title(&f, &a), "Quarterly review");
    assert_eq!(f.store.folders().unwrap().len(), 1);
    let twice = plan(&[change(&a, Some("One"), None), change(&a, Some("Two"), None)]);
    assert!(f.store.apply_library_plan(&twice).is_err());

    let good = plan(&[
        change(&a, Some("New title"), Some("Clients")),
        change("gone", Some("Nobody"), Some("Nowhere")),
        change(&b, None, Some("wORK")),
    ]);
    f.store.apply_library_plan(&good).unwrap();
    let folders = f.store.folders().unwrap();
    let names: Vec<_> = folders.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["Clients", "Work"]);
    assert_eq!(f.store.meeting(&b).unwrap().folder_id, Some(work.id));
    // The person agreed to it, so it is their title now.
    write(&f, &a, Some("An automatic title"));
    assert_eq!(title(&f, &a), "New title");
    write(&f, &b, Some("An automatic title"));
    assert_eq!(title(&f, &b), "An automatic title");
}

#[test]
fn a_plan_keeps_only_real_changes() {
    let f = Fixture::new();
    f.store.create_folder("Work").unwrap();
    let mut moved = change("b", None, Some("work"));
    moved.current_folder = Some("Work".into());
    let trimmed = f
        .store
        .trim_plan(plan(&[
            change("a", Some("Quarterly review"), None),
            moved,
            change("c", Some("Quarterly review"), Some(" WORK ")),
        ]))
        .unwrap();
    assert_eq!(trimmed, plan(&[change("c", None, Some("Work"))]));
}

#[test]
fn meetings_are_described_by_their_summary_or_first_words() {
    let f = Fixture::new();
    let old = transcribed(&f, "We start in May.");
    let new = transcribed(&f, "Hello all.");
    write(&f, &old, None);
    let entries = f.store.library_entries(10).unwrap();
    let about: Vec<_> = entries
        .iter()
        .map(|e| (e.meeting_id.as_str(), e.about.as_str()))
        .collect();
    assert_eq!(
        about,
        [
            (new.as_str(), "Hello all. Agreed."),
            (old.as_str(), "They agreed.")
        ]
    );
    assert_eq!(f.store.library_entries(1).unwrap().len(), 1);
}

#[test]
fn a_title_alone_leaves_no_summary_unless_a_person_asked() {
    let f = Fixture::new();
    let id = transcribed(&f, "Words.");
    let save = |title: &str| {
        let read = f.store.transcript(&id).unwrap();
        let saved = f
            .store
            .save_summary(&read, &summary("New."), Some(title), false);
        assert_eq!(saved.unwrap(), SavedSummary::Kept { titled: true });
        f.store.summary(&id).unwrap().summary
    };
    assert!(f.store.title_is_free(&id).unwrap());
    f.store.queue_summary(&id, false).unwrap();
    assert_eq!(save("Only a title"), None);
    assert_eq!(title(&f, &id), "Only a title");
    assert!(f.store.waiting_summary(&id).unwrap().is_none());

    // Asked for while it was being written.
    f.store.queue_summary(&id, false).unwrap();
    f.store.queue_summary(&id, true).unwrap();
    assert!(f.store.waiting_summary(&id).unwrap().unwrap().asked);
    assert_eq!(save("A title again"), Some(summary("New.")));
    f.store.rename_meeting(&id, "Mine").unwrap();
    assert!(!f.store.title_is_free(&id).unwrap());
}

#[test]
fn all_that_were_never_summarised_wait_behind_the_others() {
    let f = Fixture::new();
    let long = "We start in May. ".repeat(10);
    let old = transcribed(&f, &long);
    let newer = transcribed(&f, &long);
    let short = transcribed(&f, "Hello.");
    let done = transcribed(&f, &long);
    write(&f, &done, None);
    let failed = transcribed(&f, &long);
    f.store.queue_summary(&failed, true).unwrap();
    f.store
        .fail_summary(&failed, &AppError::internal("No."))
        .unwrap();
    let backlog = |missing, waiting| {
        let expected = SummaryBacklog { missing, waiting };
        assert_eq!(f.store.summary_backlog(100).unwrap(), expected);
    };
    backlog(3, 0);
    assert_eq!(f.store.queue_backlog(100).unwrap(), 3);
    backlog(0, 3);
    assert_eq!(f.store.queue_backlog(100).unwrap(), 0);
    assert!(f.store.waiting_summary(&short).unwrap().is_none());

    // A meeting transcribed now does not wait for the old ones.
    let next = || f.store.next_summary().unwrap().unwrap();
    assert_eq!(next().meeting_id, failed, "newest first");
    let fresh = transcribed(&f, &long);
    f.store.queue_summary(&fresh, false).unwrap();
    assert_eq!(next().meeting_id, fresh);
    // Neither does one that a person asks for by itself.
    f.store.queue_summary(&old, true).unwrap();
    assert_eq!(next().meeting_id, old);
    assert!(!next().backlog);

    // One being transcribed is not offered: its words are about to change.
    f.store
        .set_meeting_status(&newer, MeetingStatus::Processing)
        .unwrap();
    // Giving up all of them leaves those two.
    f.store.drop_backlog().unwrap();
    backlog(1, 0);
    assert!(f.store.waiting_summary(&newer).unwrap().is_none());
    for id in [&fresh, &old] {
        assert!(f.store.waiting_summary(id).unwrap().is_some());
    }
}

#[test]
fn an_overview_begins_with_the_summary_once_there_is_one() {
    let f = Fixture::new();
    let id = transcribed(&f, "Good morning.");
    let before = f.store.meeting_overview(&id).unwrap();
    assert!(!before.summarised && before.opening.starts_with("Good morning."));
    write(&f, &id, None);
    let after = f.store.meeting_overview(&id).unwrap();
    assert!(after.summarised);
    assert_eq!(after.opening, "They agreed.");
}
