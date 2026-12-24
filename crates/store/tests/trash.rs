//! Meetings in the Trash: hidden everywhere, brought back whole, and never
//! gone too early.

mod common;

use common::*;
use md_store::*;
use md_types::*;
use serde_json::Value;

const DAY: i64 = 86_400_000;

fn later(days: i64) -> Moment {
    let now = Moment::now();
    Moment {
        up_ms: now.up_ms + days * DAY,
        wall_ms: now.wall_ms + days * DAY,
        ..now
    }
}

fn expired(f: &Fixture, now: &Moment) -> Vec<String> {
    f.store.expired_trash(now).unwrap()
}

/// A meeting with audio, words, notes, a folder and a quick note.
fn full(f: &Fixture) -> (String, String, String) {
    let (m, tracks) = f.meeting(1);
    write_blocks(&f.store, &m.id, &tracks[0], 3);
    f.store.finish_audio(&m.id).unwrap();
    let words = [
        segment(0, Some(0), "The budget is tight"),
        segment(2000, Some(1), "This is agreed"),
    ];
    f.store
        .replace_transcript(&m.id, &speakers(2), &words, &UsedModels::default())
        .unwrap();
    f.store
        .set_meeting_status(&m.id, MeetingStatus::Ready)
        .unwrap();
    f.store
        .save_notes_document(&m.id, &document(&[paragraph("Call Ravi about the budget")]))
        .unwrap();
    let folder = f.store.create_folder("Risk").unwrap().id;
    f.store.set_meeting_folder(&m.id, Some(&folder)).unwrap();
    let note = f.store.new_quick_note().unwrap();
    f.store
        .save_quick_note(&note, &document(&[paragraph("Beside it")]), 0, false)
        .unwrap();
    f.store.attach_quick_note(&note, Some(&m.id)).unwrap();
    (m.id, folder, note)
}

/// All that a person or the Assistant could see of it.
fn seen(f: &Fixture, id: &str, note: &str) -> Vec<Value> {
    let s = &f.store;
    let search = |text: Option<&str>| MeetingQuery {
        text: text.map(Into::into),
        ..Default::default()
    };
    let one = AssistantScope::Meetings {
        ids: vec![id.into()],
    };
    let words = ["budget".to_owned()];
    vec![
        s.list_meetings(&search(None)).unwrap().len().into(),
        s.list_meetings(&search(Some("budget")))
            .unwrap()
            .len()
            .into(),
        s.folders().unwrap()[0].meeting_count.into(),
        s.meetings_in(&AssistantScope::All).unwrap().len().into(),
        s.meetings_in(&one).unwrap().len().into(),
        s.library_entries(9).unwrap().len().into(),
        s.find_passages(&[id.into()], &words, 9)
            .unwrap()
            .len()
            .into(),
        s.summary_backlog(1).unwrap().missing.into(),
        s.quick_notes(None).unwrap()[0].meeting_id.is_some().into(),
        s.quick_note(note).unwrap().info.meeting_id.is_some().into(),
        s.jobs().unwrap().len().into(),
    ]
}

#[test]
fn a_trashed_meeting_is_hidden_everywhere_and_comes_back_whole() {
    let f = Fixture::new();
    let (id, folder, note) = full(&f);
    f.store.enqueue(&id).unwrap();
    let words = f.store.transcript(&id).unwrap();
    let passage = &words.segments[0].id;
    let before = seen(&f, &id, &note);
    assert!(before.iter().all(|v| *v == 1 || *v == true), "{before:?}");

    f.store.trash_meeting(&id).unwrap();
    let hidden = seen(&f, &id, &note);
    assert!(hidden.iter().all(|v| *v == 0 || *v == false), "{hidden:?}");
    let s = &f.store;
    for gone in [
        code(s.meeting(&id)),
        code(s.transcript(&id)),
        code(s.summary(&id)),
        code(s.notes_document(&id)),
        code(s.save_notes_document(&id, &document(&[paragraph("New")]))),
        code(s.meeting_overview(&id)),
        code(s.audio_folder(&id)),
        code(s.segment(passage)),
        code(s.edit_segment(passage, "New")),
        code(s.rename_speaker(&words.speakers[0].id, "Ravi")),
        code(s.undo(&id)),
        code(s.rename_meeting(&id, "New")),
        code(s.set_meeting_folder(&id, None)),
        code(s.enqueue(&id)),
        code(s.queue_summary(&id, true)),
        code(s.attach_quick_note(&note, Some(&id))),
        code(s.trash_meeting(&id)),
    ] {
        assert_eq!(gone, ErrorCode::NotFound);
    }
    assert_eq!(s.queue_backlog(1).unwrap(), 0);

    // Also over a restart, with all of it still there.
    let f = f.reopen();
    let trash = f.store.trash().unwrap();
    assert_eq!((trash.len(), trash[0].days_left), (1, 30));
    assert_eq!(trash[0].meeting.id, id);
    let back = f.store.restore_meeting(&id).unwrap();
    assert_eq!(back.folder_id, Some(folder));
    assert_eq!(seen(&f, &id, &note), before);
    let after = f.store.transcript(&id).unwrap();
    assert_eq!(after.segments, words.segments);
    let doc = f.store.notes_document(&id).unwrap().doc;
    assert!(doc.unwrap().to_string().contains("Call Ravi"));
    assert_eq!(*f.store.read_block(&id, 0, 2).unwrap(), pcm(0, 2));
    assert!(f.store.trash().unwrap().is_empty());
    assert_eq!(code(f.store.restore_meeting(&id)), ErrorCode::NotFound);
}

#[test]
fn work_that_waits_is_cancelled_and_work_that_runs_is_not_cut_off() {
    let f = Fixture::new();
    let (id, _, _) = full(&f);
    f.store.queue_summary(&id, true).unwrap();
    f.store.enqueue(&id).unwrap();
    let job = f.store.claim_next().unwrap().unwrap();
    assert_eq!(code(f.store.trash_meeting(&id)), ErrorCode::InvalidState);
    let cancelled = JobUpdate {
        state: Some(JobState::Cancelled),
        ..Default::default()
    };
    f.store.update_job(&job.id, cancelled).unwrap();

    f.store.requeue(&job.id).unwrap();
    f.store
        .set_meeting_status(&id, MeetingStatus::Queued)
        .unwrap();
    f.store.trash_meeting(&id).unwrap();
    assert!(!f.store.job_is_waiting().unwrap());
    assert!(f.store.claim_next().unwrap().is_none());
    assert!(f.store.next_summary().unwrap().is_none());
    assert_eq!(code(f.store.requeue(&job.id)), ErrorCode::NotFound);

    let back = f.store.restore_meeting(&id).unwrap();
    assert_eq!(back.status, MeetingStatus::Ready, "it has a transcript");
    let job = f.store.job(&job.id).unwrap();
    assert_eq!((job.state, job.can_retry), (JobState::Cancelled, true));

    // Without one it is what a cancelled meeting is.
    let (m, _) = f.meeting(1);
    f.store.enqueue(&m.id).unwrap();
    f.store.trash_meeting(&m.id).unwrap();
    let back = f.store.restore_meeting(&m.id).unwrap();
    assert_eq!(back.status, MeetingStatus::Cancelled);
}

#[test]
fn the_last_deleted_is_first_and_a_folder_may_be_gone() {
    let f = Fixture::new();
    let (first, folder, _) = full(&f);
    let (second, _) = f.meeting(1);
    f.store.trash_meeting(&second.id).unwrap();
    f.store.trash_meeting(&first).unwrap();
    let ids: Vec<_> = f.store.trashed_meetings().unwrap();
    let ids: Vec<_> = ids.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids, [first.as_str(), &second.id]);
    f.store.delete_folder(&folder).unwrap();
    let back = f.store.restore_meeting(&first).unwrap();
    assert_eq!(back.folder_id, None);
    // Deleting for good works in the Trash as anywhere.
    f.store.delete_meeting(&second.id).unwrap();
    assert!(f.store.trash().unwrap().is_empty());
}

#[test]
fn thirty_days_are_counted_and_a_wrong_clock_does_not_shorten_them() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    assert!(expired(&f, &later(400)).is_empty());
    f.store.trash_meeting(&m.id).unwrap();
    let left = |now: &Moment| f.store.trash_at(now).unwrap()[0].days_left;

    // Set to another year, forward or back, while the Mac is on.
    for years in [-60, 60] {
        let wrong = Moment {
            wall_ms: Moment::now().wall_ms + years * 365 * DAY,
            ..later(1)
        };
        assert_eq!(left(&wrong), 29);
        assert!(expired(&f, &wrong).is_empty());
    }
    assert_eq!(left(&later(10)), 20);
    assert!(expired(&f, &later(29)).is_empty());
    assert_eq!(left(&later(29)), 1);
    assert_eq!(expired(&f, &later(30)), std::slice::from_ref(&m.id));
    assert_eq!(left(&later(40)), 0);
    // It is not deleted by being listed.
    assert!(f.store.restore_meeting(&m.id).is_ok());
}

#[test]
fn a_restart_into_a_wrong_year_does_not_empty_the_trash() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    f.store.trash_meeting(&m.id).unwrap();
    let start = Moment::now().wall_ms;
    let restarted = |boot: &str, days: i64| Moment {
        boot: boot.into(),
        up_ms: 60_000,
        wall_ms: start + days * DAY,
    };
    assert!(expired(&f, &restarted("b", 4000)).is_empty());
    // Back in the right year. What is taken back is not counted twice.
    assert!(expired(&f, &restarted("c", 1)).is_empty());
    // Opened once in a while, it goes after the 30 days.
    for (boot, day) in [("d", 8), ("e", 15), ("f", 22)] {
        assert!(expired(&f, &restarted(boot, day)).is_empty(), "day {day}");
    }
    assert_eq!(expired(&f, &restarted("g", 31)), [m.id]);
}

#[test]
fn the_age_limit_shortens_the_days_that_are_left() {
    let f = Fixture::new();
    let (m, _) = f.meeting(1);
    let settings = Settings {
        transcript_retention_days: Some(3),
        ..f.store.settings().unwrap()
    };
    f.store.save_settings(&settings).unwrap();
    f.store.trash_meeting(&m.id).unwrap();
    assert_eq!(f.store.trash().unwrap()[0].days_left, 3);
}

#[test]
fn quitting_does_not_warn_about_what_was_deleted() {
    let f = Fixture::new();
    let (m, _) = f.meeting_with(RecoveryPolicy::MemoryOnly, 1);
    assert_eq!(f.store.lost_on_exit().unwrap(), 1);
    f.store.trash_meeting(&m.id).unwrap();
    assert_eq!(f.store.lost_on_exit().unwrap(), 0);
}

#[test]
fn answers_about_a_trashed_meeting_are_hidden_until_it_is_back() {
    let f = Fixture::new();
    let (id, _, _) = full(&f);
    let focus = AssistantFocus {
        meeting_id: id.clone(),
        part: MeetingPart::Transcript,
        selection: Some(AssistantSelection {
            text: "selected words".into(),
            segment_ids: vec![],
        }),
        notes_block: None,
    };
    let ask = AssistantAsk {
        conversation_id: None,
        text: "What about it?".into(),
        scope: AssistantScope::All,
        focus: Some(focus),
    };
    let finished = || FinishedAnswer {
        text: "secret".into(),
        state: MessageState::Done,
        sources: vec![],
        changes: vec![ProposedChange::DeleteMeeting {
            meeting: MeetingRef {
                meeting_id: id.clone(),
                title: "Quarterly review".into(),
            },
        }],
        model: None,
        read: vec![id.clone()],
    };
    let (c, answer) = f.store.ask_question(&ask).unwrap();
    f.store.finish_answer(&answer, finished()).unwrap();
    let before = f.store.conversation(&c.info.id).unwrap();
    let (unfinished, waiting) = f.store.ask_question(&ask).unwrap();

    f.store.trash_meeting(&id).unwrap();
    let hidden = f.store.conversation(&c.info.id).unwrap().messages;
    assert!(hidden[0].selection.is_none());
    assert_eq!(hidden[1].text, "");
    assert!(hidden[1].changes.is_empty());
    assert!(f.store.question_of(&answer).unwrap().focus.is_none());
    // One still being written is not saved.
    assert!(!f.store.finish_answer(&waiting, finished()).unwrap());
    let stopped = f.store.conversation(&unfinished.info.id).unwrap();
    assert_eq!(stopped.messages[1].state, MessageState::Stopped);
    // The window notes that it made the change, after the meeting has gone.
    let change = &before.messages[1].changes[0].id;
    f.store
        .settle_change(&answer, change, ChangeState::Applied, None)
        .unwrap();

    f.store.restore_meeting(&id).unwrap();
    let back = f.store.conversation(&c.info.id).unwrap().messages;
    assert_eq!(back[1].text, "secret");
    assert_eq!(back[1].changes[0].state, ChangeState::Applied);
    assert_eq!(back[0], before.messages[0]);
}
