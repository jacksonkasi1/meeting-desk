//! Notes as simple Markdown, for a model to read.

use serde_json::Value;

/// The start of the lines of one block, such as "- " or "> ".
#[derive(Clone, Default)]
struct Start {
    first: String,
    later: String,
}

/// Each text block in reading order, so that its position is the number
/// `NotesSpot` uses. Takes only documents that were checked.
pub(crate) fn blocks(doc: &Value) -> Vec<String> {
    let mut out = vec![];
    walk(doc, &mut Start::default(), &mut out);
    out
}

/// The id of each picture in reading order, and how many text blocks come
/// before it. One that was pasted twice counts once.
pub(crate) fn pictures(doc: &Value) -> Vec<(String, usize)> {
    fn look(node: &Value, blocks: &mut usize, out: &mut Vec<(String, usize)>) {
        match node["type"].as_str().unwrap_or_default() {
            "paragraph" | "heading" | "codeBlock" => *blocks += 1,
            "picture" => {
                let id = node["attrs"]["id"].as_str().unwrap_or_default();
                if !out.iter().any(|(known, _)| known == id) {
                    out.push((id.to_owned(), *blocks));
                }
            }
            _ => children(node).iter().for_each(|n| look(n, blocks, out)),
        }
    }
    let mut out = vec![];
    look(doc, &mut 0, &mut out);
    out
}

fn children(node: &Value) -> &[Value] {
    node["content"].as_array().map_or(&[], Vec::as_slice)
}

fn walk(node: &Value, start: &mut Start, out: &mut Vec<String>) {
    let mut block = |text: String| {
        let mut lines = text.split('\n');
        let mut block = format!("{}{}", start.first, lines.next().unwrap_or_default());
        for line in lines {
            block = format!("{block}\n{}{line}", start.later);
        }
        out.push(block);
        // A marker belongs to the first block of an item.
        start.first.clone_from(&start.later);
    };
    match node["type"].as_str().unwrap_or_default() {
        "paragraph" => block(line(node)),
        "heading" => {
            let level = node["attrs"]["level"].as_u64().unwrap_or(1) as usize;
            block(format!("{} {}", "#".repeat(level), line(node)));
        }
        "codeBlock" => block(format!("```\n{}\n```", line(node))),
        "blockquote" => {
            let mut quoted = Start {
                first: format!("{}> ", start.first),
                later: format!("{}> ", start.later),
            };
            children(node)
                .iter()
                .for_each(|n| walk(n, &mut quoted, out));
            start.first.clone_from(&start.later);
        }
        kind @ ("bulletList" | "orderedList" | "taskList") => {
            let from = node["attrs"]["start"].as_u64().unwrap_or(1);
            for (number, item) in (from..).zip(children(node)) {
                let marker = match kind {
                    "orderedList" => format!("{number}. "),
                    "taskList" if item["attrs"]["checked"] == true => "- [x] ".into(),
                    "taskList" => "- [ ] ".into(),
                    _ => "- ".into(),
                };
                let mut inside = Start {
                    first: format!("{}{marker}", start.first),
                    later: format!("{}  ", start.later),
                };
                children(item)
                    .iter()
                    .for_each(|n| walk(n, &mut inside, out));
                start.first.clone_from(&start.later);
            }
        }
        _ => children(node).iter().for_each(|n| walk(n, start, out)),
    }
}

fn line(node: &Value) -> String {
    children(node).iter().map(text).collect()
}

fn text(node: &Value) -> String {
    let Some(text) = node["text"].as_str() else {
        return "\n".into();
    };
    // Marks around spaces would not be read as marks.
    let words = text.trim();
    if words.is_empty() {
        return text.into();
    }
    let at = text.len() - text.trim_start().len();
    let (before, after) = (&text[..at], &text[at + words.len()..]);
    let mut marked = words.to_owned();
    for mark in node["marks"].as_array().into_iter().flatten() {
        marked = match mark["type"].as_str().unwrap_or_default() {
            "bold" => format!("**{marked}**"),
            "italic" => format!("*{marked}*"),
            "strike" => format!("~~{marked}~~"),
            "code" => format!("`{marked}`"),
            "link" if mark["attrs"]["href"] != words => {
                let address = mark["attrs"]["href"].as_str().unwrap_or_default();
                format!("[{marked}]({address})")
            }
            _ => marked,
        };
    }
    format!("{before}{marked}{after}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn p(text: &str) -> Value {
        json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
    }

    #[test]
    fn every_text_block_is_one_entry_in_reading_order() {
        let item = |content: Value| json!({ "type": "listItem", "content": content });
        let doc = json!({ "type": "doc", "content": [
            { "type": "heading", "attrs": { "level": 2 }, "content": [{ "type": "text", "text": "Plan" }] },
            { "type": "paragraph" },
            { "type": "bulletList", "content": [
                item(json!([p("one"), p("more"), { "type": "orderedList", "attrs": { "start": 3 },
                    "content": [item(json!([p("three")])), item(json!([p("four")]))] }])),
                item(json!([p("two")])),
            ]},
            { "type": "picture", "attrs": { "id": "x", "width": 1, "height": 1 } },
            { "type": "taskList", "content": [
                { "type": "taskItem", "attrs": { "checked": true }, "content": [p("done")] },
                { "type": "taskItem", "attrs": { "checked": false }, "content": [p("open")] },
            ]},
            { "type": "blockquote", "content": [p("said"), p("again")] },
            { "type": "codeBlock", "content": [{ "type": "text", "text": "a\nb" }] },
            { "type": "paragraph", "content": [
                { "type": "text", "text": "Read " },
                { "type": "text", "text": "this ", "marks": [{ "type": "bold" }] },
                { "type": "text", "text": "page", "marks": [{ "type": "link", "attrs": { "href": "https://a.b" } }] },
                { "type": "hardBreak" },
                { "type": "text", "text": "https://c.d", "marks": [{ "type": "link", "attrs": { "href": "https://c.d" } }] },
            ]},
        ]});
        assert_eq!(pictures(&doc), [("x".to_owned(), 7)]);
        assert_eq!(
            blocks(&doc),
            [
                "## Plan",
                "",
                "- one",
                "  more",
                "  3. three",
                "  4. four",
                "- two",
                "- [x] done",
                "- [ ] open",
                "> said",
                "> again",
                "```\na\nb\n```",
                "Read **this** [page](https://a.b)\nhttps://c.d",
            ]
        );
    }
}
