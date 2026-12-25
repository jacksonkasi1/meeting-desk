use super::*;

const UNDERSTAND: &str = "You read what a person wants done";
const LABELS: &str = "say for each one";
const PLACES: &str = "Give every meeting the folder";
const FITS: &str = "find meetings in a list";
const TITLES: &str = "You give recorded meetings titles";
const TITLE: &str = "You give a recorded meeting a title";

#[test]
fn a_folder_for_each_project_is_proposed() {
    let mut b = bed();
    b.expect(LABELS, r#"{"1": "Coimbatore", "2": "Salem"}"#);
    let reply = b.ask("Make a folder for each project");
    assert_eq!(
        Bed::plan(&reply),
        [
            ("Coimbatore branch launch", None, Some("Coimbatore")),
            ("Salem rent", None, Some("Salem"))
        ]
    );
}

#[test]
fn the_folders_a_person_names_are_the_only_ones() {
    let mut b = bed();
    b.store.create_folder("Property").unwrap();
    b.store.create_folder("Openings").unwrap();
    b.expect(PLACES, r#"{"1": "Openings", "2": "Property"}"#);
    let reply = b.ask("Sort all meetings into the folders Property and Openings");
    assert_eq!(Bed::plan(&reply).len(), 2);
    assert_eq!(Bed::plan(&reply)[1].2, Some("Property"));
}

#[test]
fn months_need_no_model() {
    let mut b = bed();
    let reply = b.ask("Make a folder for every month");
    let plan = Bed::plan(&reply);
    assert_eq!(plan.len(), 2);
    assert!(plan[0].2.unwrap().contains(" 20"));
}

#[test]
fn the_meetings_of_a_month_are_not_sorted_by_month() {
    let mut b = bed();
    b.expect(LABELS, r#"{"1": "Coimbatore", "2": "Salem"}"#);
    let reply = b.ask("Sort the meetings of the last 2 months by customer");
    assert_eq!(
        Bed::plan(&reply),
        [
            ("Coimbatore branch launch", None, Some("Coimbatore")),
            ("Salem rent", None, Some("Salem"))
        ]
    );
}

#[test]
fn hundreds_of_meetings_are_sorted_in_batches() {
    let mut b = bed();
    for _ in 0..45 {
        library::add(&b.store, &library::others()[1]);
    }
    let all = |n: usize| {
        let all: Vec<_> = (1..=n).map(|i| format!(r#""{i}": "Zenith""#)).collect();
        format!("{{{}}}", all.join(", "))
    };
    b.expect(LABELS, &all(20));
    b.expect(LABELS, &all(20));
    // The last batch is of no use twice; the others still count.
    b.expect(LABELS, "{}");
    b.expect(LABELS, "nothing");
    let reply = b.ask("Sort my meetings into folders by project");
    assert_eq!(Bed::plan(&reply).len(), 40);
    assert!(
        reply.text.contains('7'),
        "says what is left: {}",
        reply.text
    );
}

#[test]
fn when_nothing_fits_the_reply_says_what_was_looked_at() {
    let mut b = bed();
    b.expect(LABELS, "no");
    b.expect(LABELS, "no");
    let reply = b.ask("Make a folder for each project");
    assert!(
        reply.changes.is_empty() && reply.text.contains('2'),
        "{}",
        reply.text
    );
}

#[test]
fn one_meeting_moves_to_a_folder_spelled_as_it_is() {
    let mut b = bed();
    b.store.create_folder("Finance").unwrap();
    b.expect(
        UNDERSTAND,
        r#"{"do": "move", "folder": "finance", "name": null}"#,
    );
    let reply = b.beside(
        b.view(MeetingPart::Summary),
        "Move this to the finance folder",
    );
    assert_eq!(
        Bed::plan(&reply),
        [("Coimbatore branch launch", None, Some("Finance"))]
    );
}

#[test]
fn meetings_on_a_subject_are_picked_from_the_list() {
    let mut b = bed();
    b.expect(
        UNDERSTAND,
        r#"{"do": "move", "folder": "Property", "name": null}"#,
    );
    b.expect(FITS, r#"{"1": "no", "2": "yes"}"#);
    let reply = b.ask("Put the meetings on what we pay to owners in a folder called Property");
    assert_eq!(Bed::plan(&reply), [("Salem rent", None, Some("Property"))]);
}

#[test]
fn titles_are_given_found_and_checked() {
    let mut b = bed();
    b.expect(
        UNDERSTAND,
        r#"{"do": "titles", "folder": null, "name": "Opening day"}"#,
    );
    let reply = b.beside(b.view(MeetingPart::Summary), "Rename this to Opening day");
    assert_eq!(
        Bed::plan(&reply),
        [("Coimbatore branch launch", Some("Opening day"), None)]
    );

    b.earlier.clear();
    b.expect(
        UNDERSTAND,
        r#"{"do": "titles", "folder": null, "name": null}"#,
    );
    b.expect(TITLE, r#"{"title": "Opening the Coimbatore branch"}"#);
    let reply = b.beside(b.view(MeetingPart::Summary), "Give this a better title");
    assert_eq!(
        Bed::plan(&reply)[0].1,
        Some("Opening the Coimbatore branch")
    );

    b.earlier.clear();
    b.expect(TITLES, r#"{"1": null, "2": "Rent for the Salem branch"}"#);
    let reply = b.ask("Give all my meetings better titles");
    assert_eq!(
        Bed::plan(&reply),
        [("Salem rent", Some("Rent for the Salem branch"), None)]
    );

    // The others are not even shown to the model.
    b.earlier.clear();
    let title = "Recording 12";
    b.store.rename_meeting(&b.rent, title).unwrap();
    b.expect(
        UNDERSTAND,
        r#"{"do": "titles", "folder": null, "name": null}"#,
    );
    b.expect(TITLES, r#"{"1": "Rent for the Salem branch"}"#);
    let reply = b.ask("Give better titles to my recordings that are only numbered");
    assert_eq!(
        Bed::plan(&reply),
        [(title, Some("Rent for the Salem branch"), None)]
    );
}

#[test]
fn folders_are_created_renamed_and_deleted() {
    let mut b = bed();
    let old = b.store.create_folder("Travel").unwrap();
    b.expect(
        UNDERSTAND,
        r#"{"do": "create_folder", "folder": "Hiring", "name": null}"#,
    );
    let reply = b.ask("Create the folder Hiring");
    assert_eq!(
        reply.changes,
        [ProposedChange::CreateFolder {
            name: "Hiring".into()
        }]
    );
    // A name nobody gave, and then the right one.
    b.expect(
        UNDERSTAND,
        r#"{"do": "rename_folder", "folder": "Travel", "name": "Zebra"}"#,
    );
    let reply = b.ask("The folder Travel should have another name");
    assert!(reply.changes.is_empty());
    b.expect(
        UNDERSTAND,
        r#"{"do": "rename_folder", "folder": "Travel", "name": "Trips"}"#,
    );
    let reply = b.ask("The folder Travel should be called Trips");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::RenameFolder { new_name, .. }] if new_name == "Trips")
    );
    b.expect(
        UNDERSTAND,
        r#"{"do": "delete_folder", "folder": "Travel", "name": null}"#,
    );
    let reply = b.ask("Delete the folder Travel");
    assert!(
        matches!(&reply.changes[..], [ProposedChange::DeleteFolder { folder_id, .. }] if *folder_id == old.id)
    );
}

#[test]
fn a_small_context_makes_smaller_batches() {
    let mut b = bed();
    b.model.context = 2048;
    for talk in library::others() {
        library::add(&b.store, &talk);
    }
    for _ in 0..8 {
        b.expect(LABELS, r#"{"1": "Work", "2": "Work", "3": "Work", "4": "Work", "5": "Work", "6": "Work", "7": "Work", "8": "Work"}"#);
    }
    let ask = AssistantAsk {
        conversation_id: None,
        text: "Make a folder for each project".into(),
        scope: AssistantScope::All,
        focus: None,
    };
    let cancel = CancelToken::default();
    let mut mind = Mind {
        model: &mut b.model,
        store: &b.store,
        live: None,
        cancel: &cancel,
        tell: &mut |_| {},
        near: &mut |_| vec![],
        may_see: false,
    };
    let reply = answer(
        &mut mind,
        Asked {
            ask,
            earlier: vec![],
        },
    )
    .unwrap();
    assert_eq!(Bed::plan(&reply).len(), 8);
}
