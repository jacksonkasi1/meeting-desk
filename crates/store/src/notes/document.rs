//! Checks a document of the editor against the list in docs/notes.md. What is
//! saved is built anew from what was understood, so nothing else gets in.

use super::links;
use crate::error::invalid;
use md_types::{AppError, Result};
use serde_json::{json, Map, Value};

/// Characters in the notes of one meeting.
const MAX_TEXT: usize = 200_000;
const MAX_NODES: usize = 5000;
/// Also keeps the recursion far from the end of the stack.
const MAX_DEPTH: usize = 32;
const MAX_ADDRESS: usize = 4096;
/// Characters of all addresses of links together.
const MAX_ADDRESSES: usize = 1_000_000;
const MAX_SIDE: u64 = 20_000;
const MAX_FILE_NAME: usize = 255;

pub(crate) struct Document {
    pub json: String,
    /// Nothing was written.
    pub blank: bool,
    /// The text between pictures and files, a line for each block.
    pub runs: Vec<String>,
    /// Ids that must exist.
    pub pictures: Vec<String>,
    pub files: Vec<String>,
}

/// What may stand at one place.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Blocks,
    ListItems,
    TaskItems,
    /// Text with marks, and line breaks.
    Line,
    /// Text alone.
    Code,
}

#[derive(Default)]
struct Walk {
    nodes: usize,
    text: usize,
    addresses: usize,
    written: bool,
    run: Option<String>,
    runs: Vec<String>,
    pictures: Vec<String>,
    files: Vec<String>,
}

/// Names no content, because errors must not.
fn refused() -> AppError {
    invalid("These notes hold something Meeting Desk cannot keep.")
}

fn too_long() -> AppError {
    invalid("These notes are too long. A meeting can have up to 200,000 characters.")
}

/// Null stands for notes from which everything was taken out.
pub(crate) fn check_or_none(doc: &Value) -> Result<Document> {
    if doc.is_null() {
        return check(&json!({ "type": "doc" }));
    }
    check(doc)
}

pub(crate) fn check(doc: &Value) -> Result<Document> {
    let mut walk = Walk::default();
    let doc = object(doc, &["type", "content", "attrs"])?;
    if doc.get("type").and_then(Value::as_str) != Some("doc") {
        return Err(refused());
    }
    attributes(doc, &[])?;
    let content = walk.content(doc, Place::Blocks, 1)?;
    walk.end_run();
    Ok(Document {
        json: json!({ "type": "doc", "content": content }).to_string(),
        blank: !walk.written,
        runs: walk.runs,
        pictures: walk.pictures,
        files: walk.files,
    })
}

fn object<'a>(value: &'a Value, keys: &[&str]) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .filter(|o| o.keys().all(|k| keys.contains(&k.as_str())))
        .ok_or_else(refused)
}

/// The attributes of a node or mark. The editor also names those that are not
/// set, as null; these are left out.
fn attributes<'a>(node: &'a Map<String, Value>, known: &[&str]) -> Result<Map<String, Value>> {
    let none = Map::new();
    let attributes: &'a Map<String, Value> = match node.get("attrs") {
        None | Some(Value::Null) => return Ok(none),
        Some(value) => value.as_object().ok_or_else(refused)?,
    };
    let set = attributes.iter().filter(|(_, value)| !value.is_null());
    let mut kept = none;
    for (name, value) in set {
        if !known.contains(&name.as_str()) {
            return Err(refused());
        }
        kept.insert(name.clone(), value.clone());
    }
    Ok(kept)
}

fn number(attributes: &Map<String, Value>, name: &str, up_to: u64) -> Result<u64> {
    attributes
        .get(name)
        .and_then(Value::as_u64)
        .filter(|n| *n <= up_to)
        .ok_or_else(refused)
}

fn string<'a>(attributes: &'a Map<String, Value>, name: &str, up_to: usize) -> Result<&'a str> {
    attributes
        .get(name)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty() && s.chars().count() <= up_to)
        .ok_or_else(refused)
}

impl Walk {
    fn content(
        &mut self,
        node: &Map<String, Value>,
        place: Place,
        depth: usize,
    ) -> Result<Vec<Value>> {
        let Some(content) = node.get("content") else {
            return Ok(vec![]);
        };
        if depth >= MAX_DEPTH {
            return Err(invalid(
                "These notes have too many levels inside each other.",
            ));
        }
        content
            .as_array()
            .ok_or_else(refused)?
            .iter()
            .map(|child| self.node(child, place, depth + 1))
            .collect()
    }

    fn node(&mut self, node: &Value, place: Place, depth: usize) -> Result<Value> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            return Err(invalid("These notes have too many separate parts."));
        }
        let kind = node
            .get("type")
            .and_then(Value::as_str)
            .ok_or_else(refused)?;
        let allowed = match kind {
            "text" => matches!(place, Place::Line | Place::Code),
            "hardBreak" => place == Place::Line,
            "listItem" => place == Place::ListItems,
            "taskItem" => place == Place::TaskItems,
            _ => place == Place::Blocks,
        };
        if !allowed {
            return Err(refused());
        }
        if kind == "text" {
            return self.text(node, place);
        }
        let node = object(node, &["type", "attrs", "content"])?;
        let mut kept = Map::new();
        // What it holds, whether that may be missing, and its attributes.
        let (inside, may_be_empty) = match kind {
            "paragraph" => {
                attributes(node, &[])?;
                (Some(Place::Line), true)
            }
            "heading" => {
                let level = number(&attributes(node, &["level"])?, "level", 3)?;
                if level == 0 {
                    return Err(refused());
                }
                kept.insert("level".into(), level.into());
                (Some(Place::Line), true)
            }
            "codeBlock" => {
                attributes(node, &[])?;
                (Some(Place::Code), true)
            }
            "blockquote" | "listItem" => {
                attributes(node, &[])?;
                (Some(Place::Blocks), false)
            }
            "bulletList" => {
                attributes(node, &[])?;
                (Some(Place::ListItems), false)
            }
            "orderedList" => {
                let found = attributes(node, &["start"])?;
                if !found.is_empty() {
                    let start = number(&found, "start", 1_000_000_000)?;
                    kept.insert("start".into(), start.into());
                }
                (Some(Place::ListItems), false)
            }
            "taskList" => {
                attributes(node, &[])?;
                (Some(Place::TaskItems), false)
            }
            "taskItem" => {
                let found = attributes(node, &["checked"])?;
                let checked = match found.get("checked") {
                    None => false,
                    Some(value) => value.as_bool().ok_or_else(refused)?,
                };
                kept.insert("checked".into(), checked.into());
                (Some(Place::Blocks), false)
            }
            "horizontalRule" | "hardBreak" => {
                attributes(node, &[])?;
                (None, true)
            }
            "picture" => {
                let found = attributes(node, &["id", "width", "height"])?;
                let id = string(&found, "id", 64)?;
                for side in ["width", "height"] {
                    let length = number(&found, side, MAX_SIDE)?;
                    kept.insert(side.into(), length.into());
                }
                kept.insert("id".into(), id.into());
                self.pictures.push(id.to_owned());
                (None, true)
            }
            "file" => {
                let found = attributes(node, &["id", "name", "bytes"])?;
                let id = string(&found, "id", 64)?;
                let name = string(&found, "name", MAX_FILE_NAME)?;
                kept.insert("id".into(), id.into());
                kept.insert("name".into(), name.into());
                let bytes = number(&found, "bytes", u64::from(u32::MAX))?;
                kept.insert("bytes".into(), bytes.into());
                self.files.push(id.to_owned());
                (None, true)
            }
            _ => return Err(refused()),
        };
        match kind {
            "paragraph" | "heading" | "codeBlock" => match &mut self.run {
                Some(run) => run.push('\n'),
                none => *none = Some(String::new()),
            },
            "picture" | "file" => self.end_run(),
            "hardBreak" => self.write("\n"),
            _ => {}
        }
        // An empty line alone is what an editor shows before anything is
        // written. Anything else was put there.
        self.written |= !matches!(kind, "paragraph" | "hardBreak");

        let content = match inside {
            Some(place) => self.content(node, place, depth)?,
            None if node
                .get("content")
                .is_some_and(|c| c.as_array().is_none_or(|c| !c.is_empty())) =>
            {
                return Err(refused());
            }
            None => vec![],
        };
        if content.is_empty() && !may_be_empty {
            return Err(refused());
        }
        let mut out = Map::new();
        out.insert("type".into(), kind.into());
        if !kept.is_empty() {
            out.insert("attrs".into(), kept.into());
        }
        if !content.is_empty() {
            out.insert("content".into(), content.into());
        }
        Ok(out.into())
    }

    fn text(&mut self, node: &Value, place: Place) -> Result<Value> {
        let node = object(node, &["type", "text", "marks"])?;
        let text = node
            .get("text")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .ok_or_else(refused)?;
        self.text += text.chars().count();
        if self.text > MAX_TEXT {
            return Err(too_long());
        }
        let mut marks: Vec<Value> = vec![];
        let none = vec![];
        let given = match node.get("marks") {
            None => &none,
            Some(marks) => marks.as_array().ok_or_else(refused)?,
        };
        for mark in given {
            let mark = object(mark, &["type", "attrs"])?;
            let kind = mark
                .get("type")
                .and_then(Value::as_str)
                .ok_or_else(refused)?;
            if place == Place::Code || marks.iter().any(|m| m["type"] == kind) {
                return Err(refused());
            }
            marks.push(match kind {
                "bold" | "italic" | "underline" | "strike" | "code" => {
                    attributes(mark, &[])?;
                    json!({ "type": kind })
                }
                "link" => {
                    let found = attributes(mark, &["href"])?;
                    let address = string(&found, "href", MAX_ADDRESS)?;
                    if !links::is_allowed(address) {
                        return Err(invalid(
                            "A link in these notes does not lead to a web page.",
                        ));
                    }
                    self.addresses += address.len();
                    if self.addresses > MAX_ADDRESSES {
                        return Err(too_long());
                    }
                    json!({ "type": kind, "attrs": { "href": address } })
                }
                _ => return Err(refused()),
            });
        }
        self.written |= !text.trim().is_empty();
        self.write(text);
        let mut out = json!({ "type": "text", "text": text });
        if !marks.is_empty() {
            out["marks"] = marks.into();
        }
        Ok(out)
    }

    fn write(&mut self, text: &str) {
        self.run.get_or_insert_default().push_str(text);
    }

    fn end_run(&mut self) {
        if let Some(run) = self.run.take().filter(|r| !r.trim().is_empty()) {
            self.runs.push(run);
        }
    }
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
