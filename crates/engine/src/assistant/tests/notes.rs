use super::*;
use MeetingPart::Notes;

const CORRECT: &str = "Correct the spelling";
const WRITE: &str = "You write something for a person's own notes";

fn note(reply: &Reply) -> (&NotesSpot, &str, &str) {
    match &reply.changes[..] {
        [ProposedChange::Notes {
            spot,
            before,
            markdown,
            ..
        }] => (spot, before, markdown),
        other => panic!("not a note: {other:?}, {}", reply.text),
    }
}

fn with_notes() -> Bed {
    let b = bed();
    library::notes(
        &b.store,
        &b.launch,
        &[
            "## Key Points",
            "Ask Selvam about parking",
            "Teh budget is too high",
        ],
    );
    b
}

fn at_cursor(b: &Bed) -> AssistantFocus {
    AssistantFocus {
        notes_block: Some(1),
        ..b.view(Notes)
    }
}

#[test]
fn notes_are_written_from_the_meeting_at_the_cursor_or_the_end() {
    let mut b = with_notes();
    b.expect(WRITE, "```markdown\n- [ ] Call the landlord [3]\n```");
    let reply = b.beside(
        at_cursor(&b),
        "Write what Arun said about the landlord into my notes",
    );
    assert_eq!(
        note(&reply),
        (&NotesSpot::Cursor, "", "- [ ] Call the landlord")
    );

    b.earlier.clear();
    b.expect(WRITE, "- Call");
    let reply = b.beside(
        b.view(MeetingPart::Transcript),
        "Write what Arun said about the landlord into my notes",
    );
    assert_eq!(note(&reply).0, &NotesSpot::End);
}

#[test]
fn words_to_write_down_do_not_name_another_meeting() {
    let mut b = with_notes();
    // Beside the launch, asking about all meetings.
    let text = "Add to my notes: ask about the Salem rent";
    let reply = b
        .request(text, AssistantScope::All, Some(at_cursor(&b)))
        .unwrap();
    assert_eq!(note(&reply).2, "ask about the Salem rent");
    match &reply.changes[0] {
        ProposedChange::Notes { meeting_title, .. } => {
            assert_eq!(meeting_title, "Coimbatore branch launch");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn what_the_summary_has_is_copied() {
    let mut b = with_notes();
    let reply = b.beside(at_cursor(&b), "Write the action items into my notes");
    let all = "- [ ] Arun: Confirm the opening date with the landlord by Friday\n- [ ] Send the invitations next week";
    assert_eq!(note(&reply).2, all);
    b.earlier.clear();
    let reply = b.beside(at_cursor(&b), "Add the action items for Arun to my notes");
    assert_eq!(note(&reply).2, all.lines().next().unwrap());
}

#[test]
fn dictated_notes_need_no_model_and_find_their_heading() {
    let mut b = with_notes();
    let reply = b.beside(at_cursor(&b), "Add a note under Key Points: ring the bank");
    let after = NotesSpot::After {
        block: 0,
        text: "## Key Points".into(),
    };
    assert_eq!(note(&reply), (&after, "", "ring the bank"));
}

#[test]
fn a_selection_is_replaced() {
    let mut b = with_notes();
    b.expect(CORRECT, "The budget is too high");
    let focus = b.selected(Notes, "Teh budget is too high", &[]);
    let reply = b.beside(focus, "Fix the spelling");
    assert_eq!(
        note(&reply),
        (
            &NotesSpot::Selection,
            "Teh budget is too high",
            "The budget is too high"
        )
    );
}

#[test]
fn blocks_are_corrected_and_removed_in_their_place() {
    let mut b = with_notes();
    b.expect(CORRECT, "Key Points");
    b.expect(CORRECT, "Ask Selvam about parking");
    b.expect(CORRECT, "The budget is too high");
    let reply = b.beside(at_cursor(&b), "Fix the spelling in my notes");
    let (spot, before, after) = note(&reply);
    assert_eq!(
        spot,
        &NotesSpot::Replace {
            block: 2,
            text: "Teh budget is too high".into()
        }
    );
    assert_eq!(
        (before, after),
        ("Teh budget is too high", "The budget is too high")
    );

    b.earlier.clear();
    b.expect("You find which blocks", r#"{"blocks": [2]}"#);
    let reply = b.beside(at_cursor(&b), "Remove the line about parking from my notes");
    let (spot, _, after) = note(&reply);
    assert!(matches!(spot, NotesSpot::Replace { block: 1, .. }));
    assert_eq!(after, "");
}

#[test]
fn a_proposed_note_can_be_made_shorter() {
    let mut b = with_notes();
    b.expect(WRITE, "Call the landlord on Thursday about the opening");
    b.beside(at_cursor(&b), "Write into my notes what Arun does");
    b.expect("shorter", "Call the landlord");
    let reply = b.beside(at_cursor(&b), "make it shorter");
    assert_eq!(note(&reply), (&NotesSpot::Cursor, "", "Call the landlord"));
}

#[test]
fn without_notes_or_a_meeting_it_says_so() {
    let mut b = bed();
    let reply = b.beside(b.view(Notes), "Fix the spelling in my notes");
    assert!(reply.changes.is_empty() && !reply.text.is_empty());
    let reply = b.ask("Write the action items into my notes");
    assert!(reply.changes.is_empty() && !reply.text.is_empty());
}

#[test]
fn offered_changes_keep_lines_marks_and_links() {
    let mut b = with_notes();
    let text = "- [ ] we gotta call [the bank](https://bank.example) on Monday\n- Selvam knows somebody at the bank";
    let focus = b.selected(Notes, text, &[]);
    // The link is lost, so this line stays as it was.
    b.expect("in a professional tone", "We must call the bank on Monday");
    b.expect(
        "in a professional tone",
        "The bank employs a contact of Selvam",
    );
    let reply = b.beside(focus, "Rewrite this in a more professional tone");
    let lines: Vec<_> = note(&reply).2.lines().collect();
    assert_eq!(lines[0], text.lines().next().unwrap());
    assert_eq!(lines[1], "- The bank employs a contact of Selvam");
}

#[test]
fn all_notes_are_polished_block_by_block() {
    let mut b = with_notes();
    b.expect("make it read smoothly", "Ask Selvam about the parking");
    b.expect("make it read smoothly", "The budget is too high");
    let reply = b.beside(at_cursor(&b), "Polish all my notes");
    assert_eq!(reply.changes.len(), 2, "{}", reply.text);
}

#[test]
fn every_offered_change_works_on_a_selection_and_on_all_notes() {
    const TRANSLATE: &str = "You are a translator";
    let asks = [
        (
            "Polish *",
            "make it read smoothly",
            "Teh budget is much too high",
        ),
        (
            "Rewrite * in a more professional tone",
            "in a professional tone",
            "The budget exceeds what we planned",
        ),
        (
            "Rewrite * in a more casual tone",
            "in a casual",
            "The budget's way too high",
        ),
        ("Shorten *", "shorter", "Budget too high"),
        ("Fix the grammar in *", CORRECT, "The budget is too high"),
        ("Translate * into Tamil", TRANSLATE, "பட்ஜெட் மிக அதிகம்"),
    ];
    for (ask, step, new) in asks {
        let warns = step == TRANSLATE;
        // What a model says around the text is not a part of it.
        let answer = match warns {
            true => new.to_owned(),
            false => format!("Here is the text: \"{new}\""),
        };
        let mut b = with_notes();
        let focus = b.selected(Notes, "- Teh budget is too high", &[]);
        b.expect(step, &answer);
        let reply = b.beside(focus, &ask.replace('*', "this"));
        let (spot, _, text) = note(&reply);
        assert_eq!((spot, text), (&NotesSpot::Selection, &*format!("- {new}")));
        assert_eq!(reply.text.contains("check the translation"), warns);

        b.earlier.clear();
        // Only some of them touch a heading of two words.
        if step == CORRECT {
            b.expect(step, "Key Points");
        }
        if warns {
            b.expect(step, "முக்கிய புள்ளிகள்");
            b.expect(step, "செல்வத்திடம் பார்க்கிங் பற்றிக் கேள்");
        } else {
            b.expect(step, "Ask Selvam about parking");
            if ask.contains("tone") {
                b.expect("in other words", "Ask Selvam about parking");
            }
        }
        b.expect(step, &answer);
        let reply = b.beside(at_cursor(&b), &ask.replace('*', "all my notes"));
        assert_eq!(reply.changes.len(), if warns { 3 } else { 1 }, "{ask}");
        assert_eq!(reply.text.contains("check the translation"), warns);
    }
}
