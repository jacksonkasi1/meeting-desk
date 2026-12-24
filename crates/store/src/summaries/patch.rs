//! Puts changed lines into a document that a person has edited, and leaves
//! everything else in it as it is.

use super::document::{
    children, heading, is_block, kind, lines, list, outline, paragraph, Line, Part,
};
use md_types::SummaryContent;
use serde_json::{json, Map, Value};

/// Marks a block while the document around it changes. Never saved.
const TAG: &str = "#";

/// Pairs of positions that say the same, in order, as many as there can be.
fn common(old: &[String], new: &[String]) -> Vec<(usize, usize)> {
    let mut length = vec![vec![0usize; new.len() + 1]; old.len() + 1];
    for i in (0..old.len()).rev() {
        for j in (0..new.len()).rev() {
            length[i][j] = if old[i] == new[j] {
                length[i + 1][j + 1] + 1
            } else {
                length[i + 1][j].max(length[i][j + 1])
            };
        }
    }
    let (mut i, mut j, mut found) = (0, 0, vec![]);
    while i < old.len() && j < new.len() {
        if old[i] == new[j] {
            found.push((i, j));
            (i, j) = (i + 1, j + 1);
        } else if length[i + 1][j] >= length[i][j + 1] {
            i += 1;
        } else {
            j += 1;
        }
    }
    found
}

fn tag_blocks(node: &mut Value, next: &mut usize) {
    if is_block(node) {
        node[TAG] = (*next).into();
        *next += 1;
        return;
    }
    let inside = node.get_mut("content").and_then(Value::as_array_mut);
    inside
        .into_iter()
        .flatten()
        .for_each(|n| tag_blocks(n, next));
}

fn untag(node: &mut Value) {
    if let Some(node) = node.as_object_mut() {
        node.remove(TAG);
        let inside = node.get_mut("content").and_then(Value::as_array_mut);
        inside.into_iter().flatten().for_each(untag);
    }
}

/// Changes the list of nodes that holds the block. The function gets the list,
/// the position in it, and whether the block is there or deeper inside.
fn at(
    node: &mut Value,
    block: usize,
    change: &mut dyn FnMut(&mut Vec<Value>, usize, bool),
) -> bool {
    let Some(content) = node.get_mut("content").and_then(Value::as_array_mut) else {
        return false;
    };
    for i in 0..content.len() {
        if is_block(&content[i]) {
            if content[i][TAG] == block {
                change(content, i, true);
                return true;
            }
        } else if at(&mut content[i], block, change) {
            change(content, i, false);
            return true;
        }
    }
    false
}

fn set_text(doc: &mut Value, block: usize, text: &str) {
    at(doc, block, &mut |nodes, i, here| {
        if here {
            nodes[i]["content"] = reworded(children(&nodes[i]), text).into();
        }
    });
}

/// Takes out a block, and the item and list around it when nothing is left.
fn remove(doc: &mut Value, block: usize) {
    at(doc, block, &mut |nodes, i, here| {
        let inside = children(&nodes[i]);
        if here || inside.is_empty() {
            nodes.remove(i);
        } else if matches!(kind(&nodes[i]), "listItem" | "taskItem")
            && kind(&inside[0]) != "paragraph"
        {
            // An item starts with a line of its own.
            if let Some(content) = nodes[i]["content"].as_array_mut() {
                content.insert(0, json!({ "type": "paragraph" }));
            }
        }
    });
}

/// Adds a line after a block: an item of its list, or a paragraph.
fn insert_after(doc: &mut Value, block: usize, text: &str, tag: usize) {
    let mut line = paragraph(text);
    line[TAG] = tag.into();
    let mut in_list = false;
    let items = |node: &Value| match kind(node) {
        "listItem" => Some(json!({ "type": "listItem" })),
        "taskItem" => Some(json!({ "type": "taskItem", "attrs": { "checked": false } })),
        _ => None,
    };
    at(doc, block, &mut |nodes, i, _| {
        let Some(mut item) = items(&nodes[i]).filter(|_| !in_list) else {
            return;
        };
        item["content"] = json!([line]);
        nodes.insert(i + 1, item);
        in_list = true;
    });
    if !in_list {
        at(doc, block, &mut |nodes, i, here| {
            if here {
                nodes.insert(i + 1, line.clone());
            }
        });
    }
}

/// One character with its marks; a line break is a space that is not text.
struct Letter {
    c: char,
    node: Map<String, Value>,
}

fn letters(nodes: &[Value]) -> Vec<Letter> {
    let mut out = vec![];
    for node in nodes {
        let mut like = node.as_object().cloned().unwrap_or_default();
        match like.remove("text") {
            Some(Value::String(text)) => out.extend(text.chars().map(|c| Letter {
                c,
                node: like.clone(),
            })),
            _ => out.push(Letter { c: ' ', node: like }),
        }
    }
    out
}

fn joined(letters: impl IntoIterator<Item = Letter>) -> Vec<Value> {
    let mut out: Vec<(Map<String, Value>, String)> = vec![];
    for Letter { c, node } in letters {
        let text = node["type"] == "text";
        match out.last_mut() {
            Some((last, words)) if text && *last == node => words.push(c),
            _ => out.push((node, if text { c.into() } else { String::new() })),
        }
    }
    let nodes = out.into_iter().map(|(mut node, words)| {
        if !words.is_empty() {
            node.insert("text".into(), words.into());
        }
        node.into()
    });
    nodes.collect()
}

/// The new words. Whole words that stay at either end keep how they look.
fn reworded(nodes: &[Value], text: &str) -> Vec<Value> {
    let mut old = letters(nodes);
    let new: Vec<char> = text.chars().collect();
    let shorter = old.len().min(new.len());
    let same = |a: char, b: char| a == b || a.is_whitespace() && b.is_whitespace();
    let edge = |c: Option<char>| c.is_none_or(char::is_whitespace);
    let was = |i: usize| old.get(i).map(|l| l.c);
    let is = |i: usize| new.get(i).copied();
    let mut start = (0..shorter).take_while(|&i| same(old[i].c, new[i])).count();
    while start > 0 && !edge(is(start - 1)) && !(edge(is(start)) && edge(was(start))) {
        start -= 1;
    }
    let mut end = (0..shorter - start)
        .take_while(|&i| same(old[old.len() - 1 - i].c, new[new.len() - 1 - i]))
        .count();
    let before = |all: usize, end: usize| (all - end).checked_sub(1);
    while end > 0
        && !edge(is(new.len() - end))
        && !(edge(before(new.len(), end).and_then(is))
            && edge(before(old.len(), end).and_then(was)))
    {
        end -= 1;
    }
    let tail = old.split_off(old.len() - end);
    let replaced = old.split_off(start);
    // What replaces words that all looked the same looks like them.
    let plain = json!({ "type": "text" });
    let like = replaced
        .first()
        .map(|l| l.node.clone())
        .filter(|first| replaced.iter().all(|l| l.node == *first))
        .filter(|first| first["type"] == "text" && !is_link(first))
        .unwrap_or_else(|| plain.as_object().cloned().unwrap_or_default());
    let middle = new[start..new.len() - end].iter().map(|&c| Letter {
        c,
        node: like.clone(),
    });
    joined(old.into_iter().chain(middle).chain(tail))
}

fn is_link(node: &Map<String, Value>) -> bool {
    let mut marks = node
        .get("marks")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    marks.any(|m| m["type"] == "link")
}

struct Patch {
    doc: Value,
    /// For the next line that is added.
    tag: usize,
}

impl Patch {
    fn part(&mut self, part: Part, old: &[Line], new: &[String], title: Option<usize>) {
        let before: Vec<String> = old.iter().map(|l| l.text.trim().to_owned()).collect();
        let mut kept = common(&before, new);
        kept.push((old.len(), new.len()));
        let (mut i, mut j) = (0, 0);
        let mut last = None;
        for (next_old, next_new) in kept {
            while i < next_old && j < next_new {
                set_text(&mut self.doc, old[i].block, &new[j]);
                last = Some(old[i].block);
                (i, j) = (i + 1, j + 1);
            }
            for line in &old[i..next_old] {
                remove(&mut self.doc, line.block);
            }
            if j < next_new {
                last = Some(self.add(part, last, &new[j..next_new], title));
            }
            if next_old < old.len() {
                last = Some(old[next_old].block);
            }
            (i, j) = (next_old + 1, next_new + 1);
        }
        if let (true, false, Some(title)) = (new.is_empty(), old.is_empty(), title) {
            remove(&mut self.doc, title);
        }
    }

    /// Returns the last block that was added.
    fn add(
        &mut self,
        part: Part,
        after: Option<usize>,
        new: &[String],
        title: Option<usize>,
    ) -> usize {
        if let Some(mut last) = after {
            for line in new {
                insert_after(&mut self.doc, last, line, self.tag);
                last = self.tag;
                self.tag += 1;
            }
            return last;
        }
        let mut nodes: Vec<Value> = match part {
            Part::Overview => new.iter().map(|l| paragraph(l)).collect(),
            _ => vec![list(part, new)],
        };
        nodes.iter_mut().for_each(|n| tag_blocks(n, &mut self.tag));
        let top = self.doc["content"].as_array().map_or(0, Vec::len);
        let mut place = if part == Part::Overview { 0 } else { top };
        if let Some(title) = title {
            // A heading deep inside something else is followed at its top level.
            let mut found = 0;
            at(&mut self.doc, title, &mut |_, i, _| found = i);
            place = found + 1;
        } else if part != Part::Overview {
            nodes.insert(0, heading(part));
        }
        if let Some(content) = self.doc["content"].as_array_mut() {
            content.splice(place..place, nodes);
        } else {
            self.doc["content"] = nodes.into();
        }
        self.tag - 1
    }
}

/// `doc` with the lines of `after`. Lines that stay keep their formatting,
/// ticks and place, and so does everything a summary has no part for.
pub(super) fn patched(doc: &Value, after: &SummaryContent) -> Value {
    let outline = outline(doc);
    let mut patch = Patch {
        doc: doc.clone(),
        tag: 0,
    };
    tag_blocks(&mut patch.doc, &mut patch.tag);
    for part in Part::ALL {
        let old: Vec<Line> = outline
            .lines
            .iter()
            .filter(|l| l.part == part)
            .cloned()
            .collect();
        let title = outline.headings.iter().find(|(p, _)| *p == part);
        patch.part(part, &old, &lines(after, part), title.map(|t| t.1));
    }
    untag(&mut patch.doc);
    patch.doc
}

#[cfg(test)]
#[path = "patch_tests.rs"]
mod tests;
