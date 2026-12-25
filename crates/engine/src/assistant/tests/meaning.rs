//! Questions in other words than those that were said. The model for that is
//! invented: see `library::meaning`.

use super::library::Talk;
use super::*;

fn talk(title: &'static str, said: &'static str) -> Talk {
    Talk {
        title,
        language: "en",
        said,
        summary: None,
    }
}

const OFFER: &str = "\
Meena: Good morning.
Vendor: The yearly charge is 1,200 rupees for each person.
Meena: I will ask Priya.";

/// Newer meetings about nothing in particular, more than can be read.
fn add_others(b: &Bed) {
    for _ in 0..45 {
        library::add(
            &b.store,
            &Talk {
                summary: Some(library::content("Lunch was good.", &[], &[], &[])),
                ..talk("Lunch talk", "Ravi: The cricket match was great.")
            },
        );
    }
}

fn backdate(b: &Bed, id: &str, days: i64) {
    use md_store::SecretStore;
    let key = b.secrets.get("database-key").unwrap().unwrap();
    let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
    let db = rusqlite::Connection::open(b.dir.path().join("data/meeting-desk.db")).unwrap();
    db.execute_batch(&format!(
        "PRAGMA key = \"x'{hex}'\"; PRAGMA busy_timeout = 5000;
         UPDATE meetings SET created_at_ms = created_at_ms - {days} * 86400000 WHERE id = '{id}'"
    ))
    .unwrap();
}

/// The number the model saw in front of these words.
fn number(material: &str, words: &str) -> String {
    let line = material.lines().find(|l| l.contains(words)).unwrap();
    line.split(']').next().unwrap()[1..].to_owned()
}

#[test]
fn an_old_meeting_is_found_without_any_of_its_words_and_cited() {
    let mut b = bed();
    let offer = library::add(&b.store, &talk("Demo", OFFER));
    add_others(&b);
    // By words alone it is out of reach.
    b.expect(ANSWER, "I did not find it.");
    b.ask("What is the price of the software?");
    let before = b.model.asked.last().unwrap().1.clone();
    assert!(!before.contains("1,200"), "{before}");

    library::index(&b.store);
    b.earlier.clear();
    b.expect(ANSWER, "1,200 rupees.");
    b.ask("What is the price of the software?");
    let material = b.model.asked.last().unwrap().1.clone();
    let number = number(&material, "1,200 rupees");
    b.earlier.clear();
    b.expect(ANSWER, &format!("It is 1,200 rupees [{number}]."));
    let reply = b.ask("What is the price of the software?");
    assert_eq!(reply.sources.len(), 1);
    assert_eq!(reply.sources[0].meeting_id, offer);
    assert_eq!(reply.sources[0].speaker.as_deref(), Some("Vendor"));
    assert!(b.read.contains(&offer));
}

#[test]
fn an_english_question_finds_what_was_said_in_tamil() {
    let mut b = bed();
    library::index(&b.store);
    add_others(&b);
    b.expect(ANSWER, "Nothing is decided.");
    b.ask("What about the garage?");
    let material = &b.model.asked[0].1;
    assert!(material.contains("வாகன நிறுத்தம் பற்றி"), "{material}");
}

#[test]
fn the_question_before_belongs_to_a_short_one() {
    let mut b = bed();
    library::add(&b.store, &talk("Demo", OFFER));
    library::index(&b.store);
    add_others(&b);
    b.expect(ANSWER, "1,200 rupees.");
    b.ask("What is the price of the software?");
    b.expect(ANSWER, "Each year.");
    b.ask("And who said that?");
    assert!(b.model.asked[0].1.contains("1,200 rupees for each person"));
}

#[test]
fn a_named_person_and_the_time_narrow_what_is_found() {
    let mut b = bed();
    let old = library::add(&b.store, &talk("Demo", OFFER));
    let said = "Asha: The charge for the hall is 900 rupees.\nRavi: The charge is too high.";
    library::add(&b.store, &talk("Hall", said));
    library::index(&b.store);
    backdate(&b, &old, 20);
    b.expect(ANSWER, "It is too high.");
    b.ask("What did Ravi say about the price in the last three days?");
    let material = &b.model.asked[0].1;
    assert!(material.contains("Ravi: The charge is too high."));
    assert!(!material.contains("1,200"), "too long ago");
}

#[test]
fn a_summary_and_notes_count_as_well() {
    let mut b = bed();
    let summed = library::add(
        &b.store,
        &Talk {
            summary: Some(library::content(
                "The office is closed for vacation in May.",
                &[],
                &[],
                &[],
            )),
            ..talk("Plans", "Ravi: Hello.")
        },
    );
    let noted = library::add(&b.store, &talk("Office", "Asha: Hello."));
    library::notes(&b.store, &noted, &["## Hello", "Days off need a form"]);
    add_others(&b);
    library::index(&b.store);
    b.expect(ANSWER, "In May.");
    b.ask("When is the next holiday?");
    let material = &b.model.asked[0].1;
    assert!(material.contains("closed for vacation in May"));
    assert!(material.contains("Days off need a form"));
    assert!(b.read.contains(&summed) && b.read.contains(&noted));
}

#[test]
fn own_notes_in_other_words_are_shown_as_such() {
    let mut b = bed();
    let id = b.launch.clone();
    library::notes(
        &b.store,
        &id,
        &["Ask about the days off in May", "Bring cake"],
    );
    let reply = b.ask("Find my notes about vacation");
    assert!(reply.sources.is_empty());
    library::index(&b.store);
    b.earlier.clear();
    let reply = b.ask("Find my notes about vacation");
    assert!(reply
        .text
        .starts_with("None of your own notes mention “vacation”. These may"));
    assert!(reply.text.contains("- Ask about the days off in May"));
    assert_eq!(reply.sources[0].meeting_id, id);
    b.earlier.clear();
    assert!(b.ask("Find my notes about elephants").sources.is_empty());
}

#[test]
fn a_place_is_found_by_what_was_talked_about() {
    let mut b = bed();
    let id = library::add(&b.store, &talk("Demo", OFFER));
    library::index(&b.store);
    let reply = b.ask("Open the part where we talked about the price");
    let first = b.store.transcript(&id).unwrap().segments[0].id.clone();
    let ProposedChange::Open {
        place:
            AppPlace::Meeting {
                meeting,
                segment_id,
                ..
            },
    } = &reply.changes[0]
    else {
        panic!("{:?}", reply.changes);
    };
    assert_eq!((&meeting.meeting_id, segment_id), (&id, &Some(first)));
}

#[test]
fn a_meeting_in_the_trash_is_not_found() {
    let mut b = bed();
    let id = library::add(&b.store, &talk("Demo", OFFER));
    library::index(&b.store);
    b.store.trash_meeting(&id).unwrap();
    b.expect(ANSWER, "I did not find it.");
    b.ask("What is the price of the software?");
    assert!(!b.model.asked[0].1.contains("1,200"));
}
