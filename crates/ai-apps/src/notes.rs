use md_store::Store;
use md_types::{AppError, ErrorCode, Result};
use serde_json::{json, Value};

/// Characters of one note.
const MAX_NOTE: usize = 20_000;

/// Adds plain text at the end of a meeting's notes, a paragraph for each line.
/// Nobody else may write these notes meanwhile.
pub fn append(store: &Store, meeting_id: &str, text: &str) -> Result<()> {
    if text.chars().count() > MAX_NOTE {
        return Err(refused("A note can have up to 20,000 characters."));
    }
    let lines = text.lines().map(|line| {
        let seen: String = line.chars().filter(|c| !c.is_control()).collect();
        seen.trim().to_owned()
    });
    let mut added: Vec<Value> = lines
        .filter(|line| !line.is_empty())
        .map(|line| json!({ "type": "paragraph", "content": [{ "type": "text", "text": line }] }))
        .collect();
    if added.is_empty() {
        return Err(refused("The note is empty."));
    }
    let mut doc = store
        .notes_document(meeting_id)?
        .doc
        .unwrap_or_else(|| json!({ "type": "doc" }));
    let mut content = match doc["content"].take() {
        Value::Array(content) => content,
        _ => vec![],
    };
    content.append(&mut added);
    doc["content"] = content.into();
    store.save_notes_document(meeting_id, &doc)
}

fn refused(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, message)
}
