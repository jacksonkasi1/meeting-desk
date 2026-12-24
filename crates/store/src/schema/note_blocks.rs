//! Migration 009: turns the rows of `note_blocks` into documents. Part of a
//! released migration, so its result must not change.

use crate::error::R;
use crate::notes::document::{self, Document};
use crate::notes::{links, write_document};
use rusqlite::Connection;
use serde_json::{json, Value};

enum Old {
    Text(String),
    Picture { id: String, width: u32, height: u32 },
}

pub(super) fn to_documents(db: &Connection) -> R<()> {
    let meetings: Vec<String> = db
        .prepare("SELECT DISTINCT meeting_id FROM note_blocks")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for meeting in meetings {
        let blocks: Vec<Old> = db
            .prepare_cached(
                "SELECT b.text, p.id, p.width, p.height
                 FROM note_blocks b LEFT JOIN note_pictures p ON p.id = b.picture_id
                 WHERE b.meeting_id = ?1 ORDER BY b.position",
            )?
            .query_map([&meeting], |r| {
                Ok(match r.get(0)? {
                    Some(text) => Old::Text(text),
                    None => Old::Picture {
                        id: r.get(1)?,
                        width: r.get(2)?,
                        height: r.get(3)?,
                    },
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        write_document(db, &meeting, &convert(&blocks)?)?;
    }
    db.execute_batch("DROP TABLE note_blocks;")?;
    Ok(())
}

fn convert(blocks: &[Old]) -> R<Document> {
    // Thousands of short lines would make more nodes than a document may
    // have. Then each piece stays one paragraph with its line breaks.
    let fine = document::check(&json!({ "type": "doc", "content": build(blocks, lines) }));
    match fine {
        Ok(document) => Ok(document),
        Err(_) => Ok(document::check(
            &json!({ "type": "doc", "content": build(blocks, whole) }),
        )?),
    }
}

fn build(blocks: &[Old], text: fn(&str) -> Vec<Value>) -> Vec<Value> {
    blocks
        .iter()
        .flat_map(|block| match block {
            Old::Text(t) => text(t),
            Old::Picture { id, width, height } => vec![json!({
                "type": "picture",
                "attrs": { "id": id, "width": width, "height": height },
            })],
        })
        .collect()
}

fn whole(text: &str) -> Vec<Value> {
    vec![json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })]
}

/// A paragraph for each line, and a list for lines that begin with "- ".
fn lines(text: &str) -> Vec<Value> {
    let mut out = vec![];
    let mut items: Vec<Value> = vec![];
    let end_list = |items: &mut Vec<Value>, out: &mut Vec<Value>| {
        if !items.is_empty() {
            out.push(json!({ "type": "bulletList", "content": std::mem::take(items) }));
        }
    };
    for line in text.trim_matches(['\n', '\r']).lines() {
        if let Some(entry) = line.strip_prefix("- ") {
            items.push(json!({ "type": "listItem", "content": [paragraph(entry)] }));
        } else {
            end_list(&mut items, &mut out);
            out.push(paragraph(line));
        }
    }
    end_list(&mut items, &mut out);
    out
}

fn paragraph(line: &str) -> Value {
    let content: Vec<Value> = links::split(line)
        .into_iter()
        .map(|(text, is_link)| {
            if is_link {
                let marks = json!([{ "type": "link", "attrs": { "href": text } }]);
                json!({ "type": "text", "text": text, "marks": marks })
            } else {
                json!({ "type": "text", "text": text })
            }
        })
        .collect();
    if content.is_empty() {
        json!({ "type": "paragraph" })
    } else {
        json!({ "type": "paragraph", "content": content })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn converted(blocks: &[Old]) -> Value {
        serde_json::from_str(&convert(blocks).unwrap().json).unwrap()
    }

    #[test]
    fn lines_lists_links_and_pictures_become_nodes() {
        let text = "Ask Ravi\n\n- first\n- see https://example.com/a.\nவணக்கம்  \n";
        let blocks = [
            Old::Text(text.into()),
            Old::Picture {
                id: "p".into(),
                width: 3,
                height: 2,
            },
            Old::Text("javascript:https://x.y".into()),
        ];
        let p = |text: &str| json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] });
        let item = |p: Value| json!({ "type": "listItem", "content": [p] });
        let link = json!({ "type": "paragraph", "content": [
            { "type": "text", "text": "see " },
            { "type": "text", "text": "https://example.com/a",
              "marks": [{ "type": "link", "attrs": { "href": "https://example.com/a" } }] },
            { "type": "text", "text": "." },
        ]});
        assert_eq!(
            converted(&blocks),
            json!({ "type": "doc", "content": [
                p("Ask Ravi"),
                { "type": "paragraph" },
                { "type": "bulletList", "content": [item(p("first")), item(link)] },
                p("வணக்கம்  "),
                { "type": "picture", "attrs": { "id": "p", "width": 3, "height": 2 } },
                p("javascript:https://x.y"),
            ]})
        );
    }

    #[test]
    fn the_longest_old_notes_lose_nothing() {
        let short_lines = "a\n".repeat(100_000);
        let document = convert(&[Old::Text(short_lines.clone())]).unwrap();
        assert_eq!(document.runs, [short_lines]);
        let many: Vec<Old> = (0..1000)
            .map(|i| Old::Text(format!("- {i}\nx\ny")))
            .collect();
        let text = convert(&many).unwrap().runs.join("\n");
        assert!((0..1000).all(|i| text.contains(&format!("{i}\nx\ny"))));
    }
}
