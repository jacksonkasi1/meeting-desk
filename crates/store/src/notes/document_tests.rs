use super::*;

fn p(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

fn doc(content: Value) -> Value {
    json!({ "type": "doc", "content": content })
}

fn marked(mark: Value) -> Value {
    doc(
        json!([{ "type": "paragraph", "content": [{ "type": "text", "text": "x", "marks": [mark] }] }]),
    )
}

fn link(href: Value) -> Value {
    marked(json!({ "type": "link", "attrs": { "href": href } }))
}

#[test]
fn every_listed_kind_is_kept_as_it_is() {
    let item = |kind: &str, attrs: Value| {
        let mut item = json!({ "type": kind, "content": [p("x"), p("y")] });
        if !attrs.is_null() {
            item["attrs"] = attrs;
        }
        item
    };
    let all_marks = json!([{ "type": "bold" }, { "type": "italic" }, { "type": "underline" },
        { "type": "strike" }, { "type": "code" },
        { "type": "link", "attrs": { "href": "mailto:a@b.example" } }]);
    let whole = doc(json!([
        { "type": "heading", "attrs": { "level": 1 }, "content": [{ "type": "text", "text": "Title" }] },
        { "type": "paragraph", "content": [
            { "type": "text", "text": "x", "marks": all_marks },
            { "type": "hardBreak" },
            { "type": "text", "text": "after" },
        ]},
        { "type": "blockquote", "content": [p("said")] },
        { "type": "bulletList", "content": [item("listItem", Value::Null)] },
        { "type": "orderedList", "attrs": { "start": 4 }, "content": [item("listItem", Value::Null)] },
        { "type": "taskList", "content": [item("taskItem", json!({ "checked": true }))] },
        { "type": "horizontalRule" },
        { "type": "codeBlock", "content": [{ "type": "text", "text": "a\nb" }] },
        { "type": "picture", "attrs": { "id": "p1", "width": 3, "height": 2 } },
        { "type": "file", "attrs": { "id": "f1", "name": "a.pdf", "bytes": 9 } },
        { "type": "paragraph" },
    ]));
    let checked = check(&whole).unwrap();
    assert_eq!(serde_json::from_str::<Value>(&checked.json).unwrap(), whole);
    assert!(!checked.blank);
    assert_eq!(
        (checked.pictures, checked.files),
        (vec!["p1".into()], vec!["f1".into()])
    );
    assert_eq!(
        checked.runs,
        ["Title\nx\nafter\nsaid\nx\ny\nx\ny\nx\ny\na\nb"]
    );
}

#[test]
fn attributes_the_editor_did_not_set_are_left_out() {
    let code = json!({ "type": "codeBlock", "attrs": { "language": null },
        "content": [{ "type": "text", "text": "x" }] });
    let checked = check(&doc(json!([code]))).unwrap();
    assert!(!checked.json.contains("language"));
    let given = json!({ "type": "link", "attrs": { "href": "https://a.b", "class": null } });
    assert!(!check(&marked(given)).unwrap().json.contains("class"));
}

#[test]
fn nothing_written_is_blank() {
    for blank in [
        json!({ "type": "doc" }),
        doc(json!([])),
        doc(json!([{ "type": "paragraph" }, { "type": "paragraph", "content": [] }])),
        doc(json!([p("  ")])),
    ] {
        assert!(check(&blank).unwrap().blank);
    }
    let list = json!({ "type": "bulletList", "content": [{ "type": "listItem", "content": [{ "type": "paragraph" }] }] });
    for written in [p("x"), list, json!({ "type": "horizontalRule" })] {
        assert!(!check(&doc(json!([written]))).unwrap().blank);
    }
}

#[test]
fn everything_else_is_refused() {
    let picture = |attrs: Value| doc(json!([{ "type": "picture", "attrs": attrs }]));
    let with = |key: &str, value: Value| {
        let mut node = p("x");
        node[key] = value;
        doc(json!([node]))
    };
    let bad = [
        json!(null),
        json!([]),
        json!("doc"),
        p("x"),
        json!({ "type": "doc", "content": {} }),
        json!({ "type": "doc", "attrs": { "x": 1 } }),
        json!({ "type": "doc", "script": "x" }),
        // Unknown kinds, and known ones in the wrong place.
        doc(json!([{ "type": "script", "content": [] }])),
        doc(json!([{ "type": "image", "attrs": { "src": "https://a.b/c.png" } }])),
        doc(json!([{ "type": "iframe" }])),
        doc(json!([doc(json!([]))])),
        doc(json!(["text"])),
        doc(json!([{ "type": "text", "text": "x" }])),
        doc(json!([{ "type": "hardBreak" }])),
        doc(json!([{ "type": "listItem", "content": [p("x")] }])),
        doc(json!([{ "type": "bulletList", "content": [p("x")] }])),
        doc(
            json!([{ "type": "taskList", "content": [{ "type": "listItem", "content": [p("x")] }] }]),
        ),
        doc(json!([{ "type": "paragraph", "content": [p("x")] }])),
        doc(json!([{ "type": "horizontalRule", "content": [p("x")] }])),
        // Nothing where the editor needs something.
        doc(json!([{ "type": "bulletList" }])),
        doc(json!([{ "type": "blockquote", "content": [] }])),
        doc(json!([{ "type": "paragraph", "content": [{ "type": "text", "text": "" }] }])),
        doc(json!([{ "type": "paragraph", "content": [{ "type": "text" }] }])),
        doc(json!([{ "type": "paragraph", "content": [{ "type": "text", "text": 5 }] }])),
        // Attributes.
        with("attrs", json!({ "style": "color:red" })),
        with("attrs", json!({ "onclick": "x()" })),
        with("attrs", json!([])),
        with("html", json!("<b>")),
        with("marks", json!([])),
        doc(json!([{ "type": "heading", "content": [] }])),
        doc(json!([{ "type": "heading", "attrs": { "level": 0 } }])),
        doc(json!([{ "type": "heading", "attrs": { "level": 4 } }])),
        doc(json!([{ "type": "heading", "attrs": { "level": "1" } }])),
        doc(json!([{ "type": "orderedList", "attrs": { "start": -1 },
            "content": [{ "type": "listItem", "content": [p("x")] }] }])),
        doc(
            json!([{ "type": "taskList", "content": [{ "type": "taskItem",
            "attrs": { "checked": "yes" }, "content": [p("x")] }] }]),
        ),
        picture(json!({ "id": "p" })),
        picture(json!({ "id": 5, "width": 1, "height": 1 })),
        picture(json!({ "id": "p", "width": 1.5, "height": 1 })),
        picture(json!({ "id": "p", "width": 1, "height": 20_001 })),
        picture(json!({ "id": "p", "width": 1, "height": 1, "src": "https://a.b" })),
        doc(
            json!([{ "type": "file", "attrs": { "id": "f", "name": "n".repeat(256), "bytes": 1 } }]),
        ),
        // Marks and links.
        marked(json!({ "type": "textStyle", "attrs": { "color": "red" } })),
        marked(json!({ "type": "bold", "attrs": { "x": 1 } })),
        marked(json!("bold")),
        marked(json!({ "type": "link" })),
        marked(json!({ "type": "link", "attrs": { "href": "https://a.b", "onclick": "x" } })),
        link(json!("javascript:alert(1)")),
        link(json!("JavaScript:alert(1)")),
        link(json!(" javascript:alert(1)")),
        link(json!("java\nscript:alert(1)")),
        link(json!("https://a.b/\u{0}")),
        link(json!("data:text/html,<script>")),
        link(json!("file:///etc/passwd")),
        link(json!("//a.b")),
        link(json!("")),
        link(json!(null)),
        link(json!(["https://a.b"])),
        link(json!(format!("https://{}", "a".repeat(MAX_ADDRESS)))),
        doc(json!([{ "type": "codeBlock", "content": [
            { "type": "text", "text": "x", "marks": [{ "type": "bold" }] }] }])),
    ];
    for (number, bad) in bad.iter().enumerate() {
        let Err(error) = check(bad) else {
            panic!("number {number} was accepted: {bad}");
        };
        assert!(!format!("{error:?}").contains("alert"));
    }
}

#[test]
fn depth_and_size_are_bounded() {
    let nested = |levels: usize| {
        let mut node = p("x");
        for _ in 0..levels {
            node = json!({ "type": "blockquote", "content": [node] });
        }
        doc(json!([node]))
    };
    // With the document, the paragraph and its text.
    assert!(check(&nested(MAX_DEPTH - 3)).is_ok());
    assert!(check(&nested(MAX_DEPTH - 2)).is_err());
    assert!(check(&nested(2000)).is_err());

    let rules = |count: usize| doc(vec![json!({ "type": "horizontalRule" }); count].into());
    assert!(check(&rules(MAX_NODES)).is_ok());
    assert!(check(&rules(MAX_NODES + 1)).is_err());

    let marked = |count: usize| {
        let address = format!("https://a.b/{}", "x".repeat(4000));
        let text = json!({ "type": "text", "text": "x",
            "marks": [{ "type": "link", "attrs": { "href": address } }] });
        doc(json!([{ "type": "paragraph", "content": vec![text; count] }]))
    };
    assert!(check(&marked(200)).is_ok());
    assert!(check(&marked(300)).is_err());
}
