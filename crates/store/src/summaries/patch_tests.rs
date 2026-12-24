use super::super::document::{from_content, to_content};
use super::*;
use md_types::ActionItem;

fn bold(text: &str) -> Value {
    json!({ "type": "text", "text": text, "marks": [{ "type": "bold" }] })
}

fn text(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

fn p(nodes: &[Value]) -> Value {
    json!({ "type": "paragraph", "content": nodes })
}

fn h(level: u8, title: &str) -> Value {
    json!({ "type": "heading", "attrs": { "level": level }, "content": [text(title)] })
}

fn bullets(items: &[Value]) -> Value {
    let items = items
        .iter()
        .map(|c| json!({ "type": "listItem", "content": c }));
    json!({ "type": "bulletList", "content": items.collect::<Vec<_>>() })
}

fn task(done: bool, line: &str) -> Value {
    json!({ "type": "taskItem", "attrs": { "checked": done }, "content": [paragraph(line)] })
}

fn content() -> SummaryContent {
    SummaryContent {
        overview: "They met.\nThey agreed.".into(),
        key_points: vec!["One".into(), "Two".into()],
        decisions: vec![],
        actions: vec![
            ActionItem {
                text: "Send it".into(),
                owner: Some("Asha".into()),
            },
            ActionItem {
                text: "Wait (a day)".into(),
                owner: None,
            },
        ],
    }
}

fn names() -> Vec<String> {
    vec!["Asha".into()]
}

/// With an added section, a nested list, formatting and a tick.
fn edited() -> Value {
    json!({ "type": "doc", "content": [
        h(1, "Vendor call"),
        p(&[text("They "), bold("met"), text(" on Monday.")]),
        h(2, "Key points"),
        bullets(&[
            json!([p(&[bold("Price"), text(" is open")]), bullets(&[json!([paragraph("Two offers")])])]),
            json!([paragraph("Two")]),
        ]),
        h(2, "Risks"),
        paragraph("The date"),
        { "type": "horizontalRule" },
        h(2, "To-dos"),
        { "type": "taskList", "content": [task(true, "Send it (Asha)"), task(false, "Call")] },
    ]})
}

#[test]
fn a_summary_and_its_document_say_the_same() {
    let doc = from_content(&content());
    assert_eq!(to_content(&doc, &names()), content());
    assert!(crate::notes::document::check(&doc).is_ok());
    let unknown = to_content(&doc, &[]);
    assert_eq!(unknown.actions[0].text, "Send it (Asha)");
}

#[test]
fn sections_of_a_person_are_not_lost() {
    let c = to_content(&edited(), &names());
    assert_eq!(c.overview, "They met on Monday.");
    assert_eq!(
        c.key_points,
        ["Price is open", "Two offers", "Two", "The date"]
    );
    assert_eq!(c.actions.len(), 2);
    assert_eq!(c.actions[0].owner.as_deref(), Some("Asha"));
}

#[test]
fn a_change_touches_only_its_lines() {
    let doc = edited();
    let mut after = to_content(&doc, &names());
    assert_eq!(patched(&doc, &after), doc);
    after.overview = "They met on Tuesday.".into();
    after.key_points[0] = "Price is settled".into();
    after.actions[1].owner = Some("Asha".into());
    let new = patched(&doc, &after);
    let mut expected = doc.clone();
    expected["content"][1] = p(&[text("They "), bold("met"), text(" on Tuesday.")]);
    expected["content"][3]["content"][0]["content"][0] = p(&[bold("Price"), text(" is settled")]);
    expected["content"][8]["content"][1] = task(false, "Call (Asha)");
    assert_eq!(new, expected);
}

#[test]
fn lines_are_added_and_taken_out_in_place() {
    let doc = edited();
    let before = to_content(&doc, &names());
    let mut after = before.clone();
    after.key_points.remove(0);
    after.decisions.push("Go".into());
    after.actions.insert(
        1,
        ActionItem {
            text: "Read".into(),
            owner: None,
        },
    );
    let new = patched(&doc, &after);
    let content = new["content"].as_array().unwrap();
    let nested = bullets(&[json!([paragraph("Two offers")])]);
    // An item keeps a line of its own above what is inside it.
    assert_eq!(
        content[3]["content"][0]["content"],
        json!([{ "type": "paragraph" }, nested])
    );
    assert_eq!(
        content[8]["content"],
        json!([
            task(true, "Send it (Asha)"),
            task(false, "Read"),
            task(false, "Call")
        ])
    );
    assert_eq!(
        content[9..],
        [h(2, "Decisions"), bullets(&[json!([paragraph("Go")])])]
    );
    assert_eq!(to_content(&new, &names()), after);
    assert!(crate::notes::document::check(&new).is_ok());

    after.actions.clear();
    after.overview = String::new();
    let new = patched(&doc, &after);
    assert_eq!(to_content(&new, &names()), after);
    let titles: Vec<_> = new["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(kind)
        .collect();
    // The ruler and the person's headings stay; the empty part goes.
    assert_eq!(
        titles,
        [
            "heading",
            "heading",
            "bulletList",
            "heading",
            "paragraph",
            "horizontalRule",
            "heading",
            "bulletList"
        ]
    );
}

#[test]
fn any_change_ends_up_in_the_document() {
    let full = content();
    let empty = SummaryContent {
        overview: String::new(),
        key_points: vec![],
        decisions: vec![],
        actions: vec![],
    };
    let mut other = full.clone();
    other.overview = "New.\nThey agreed.\nAnd left.".into();
    other.key_points = vec!["Two".into(), "One".into(), "Three".into()];
    other.decisions = vec!["Yes".into()];
    other.actions.remove(0);
    let all = [full, empty, other, to_content(&edited(), &names())];
    for doc in all
        .iter()
        .map(from_content)
        .chain([edited(), json!({ "type": "doc" })])
    {
        for after in &all {
            assert_eq!(to_content(&patched(&doc, after), &names()), *after);
        }
    }
}

#[test]
fn words_keep_their_looks_where_they_stay() {
    let old = [bold("முதல் கூட்டம்"), text(" today")];
    assert_eq!(
        reworded(&old, "முதல் கூட்டங்கள் today"),
        [bold("முதல் கூட்டங்கள்"), text(" today")]
    );
    let broken = [text("a"), json!({ "type": "hardBreak" }), text("b c")];
    assert_eq!(
        reworded(&broken, "a b d"),
        [text("a"), json!({ "type": "hardBreak" }), text("b d")]
    );
    assert_eq!(
        reworded(&[text("Send it")], "Send it today"),
        [text("Send it today")]
    );
}
