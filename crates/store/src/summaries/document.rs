//! A summary as a document that a person can change, and back: which line of
//! the document stands for what in a summary.

use md_types::{ActionItem, Summary, SummaryContent};
use serde_json::{json, Value};

/// The parts of a summary, in the order they are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Overview,
    KeyPoints,
    Decisions,
    ToDos,
}

impl Part {
    pub const ALL: [Self; 4] = [
        Self::Overview,
        Self::KeyPoints,
        Self::Decisions,
        Self::ToDos,
    ];

    /// Its heading. The overview has none.
    pub fn title(self) -> &'static str {
        match self {
            Self::Overview => "",
            Self::KeyPoints => "Key points",
            Self::Decisions => "Decisions",
            Self::ToDos => "To-dos",
        }
    }

    fn named(heading: &str) -> Option<Self> {
        let words = heading.trim().trim_end_matches(':').to_lowercase();
        match words.as_str() {
            "key points" => Some(Self::KeyPoints),
            "decisions" => Some(Self::Decisions),
            "to-dos" | "to dos" | "todos" | "action items" | "actions" => Some(Self::ToDos),
            _ => None,
        }
    }
}

/// One text block, by its position among all blocks of the document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Line {
    pub block: usize,
    pub part: Part,
    pub text: String,
}

pub(super) fn children(node: &Value) -> &[Value] {
    node["content"].as_array().map_or(&[], Vec::as_slice)
}

pub(super) fn kind(node: &Value) -> &str {
    node["type"].as_str().unwrap_or_default()
}

pub(super) fn is_block(node: &Value) -> bool {
    matches!(kind(node), "paragraph" | "heading" | "codeBlock")
}

/// The words of a block. A line break counts as a space.
pub(super) fn words(block: &Value) -> String {
    let texts = children(block)
        .iter()
        .map(|n| n["text"].as_str().unwrap_or(" "));
    texts.collect::<String>().replace('\n', " ")
}

#[derive(Default)]
pub(super) struct Outline {
    pub lines: Vec<Line>,
    /// The heading of a part, by its block.
    pub headings: Vec<(Part, usize)>,
}

struct Walk {
    out: Outline,
    block: usize,
    part: Part,
    level: u64,
}

impl Walk {
    fn node(&mut self, node: &Value, to_do: bool) {
        if !is_block(node) {
            let to_do = to_do || kind(node) == "taskItem";
            children(node).iter().for_each(|n| self.node(n, to_do));
            return;
        }
        let block = self.block;
        self.block += 1;
        let text = words(node);
        if kind(node) == "heading" {
            self.heading(&text, node["attrs"]["level"].as_u64().unwrap_or(1), block);
        } else if !text.trim().is_empty() {
            self.out.lines.push(Line {
                block,
                part: if to_do { Part::ToDos } else { self.part },
                text,
            });
        }
    }

    fn heading(&mut self, text: &str, level: u64, block: usize) {
        if let Some(part) = Part::named(text) {
            self.out.headings.push((part, block));
            (self.part, self.level) = (part, level);
        } else if self.part != Part::Overview && level <= self.level {
            // A person's own section. Its lines are points like the others.
            self.part = Part::KeyPoints;
        }
    }
}

pub(super) fn outline(doc: &Value) -> Outline {
    let mut walk = Walk {
        out: Outline::default(),
        block: 0,
        part: Part::Overview,
        level: 1,
    };
    walk.node(doc, false);
    walk.out
}

pub(super) fn to_do(item: &ActionItem) -> String {
    match &item.owner {
        Some(owner) => format!("{} ({owner})", item.text),
        None => item.text.clone(),
    }
}

/// Only names known in the meeting count: other words in brackets are text.
fn action(line: &str, names: &[String]) -> ActionItem {
    let split = line
        .trim_end()
        .strip_suffix(')')
        .and_then(|l| l.rsplit_once(" ("))
        .filter(|(_, owner)| names.iter().any(|n| n == owner));
    let (text, owner) = match split {
        Some((text, owner)) => (text, Some(owner.to_owned())),
        None => (line, None),
    };
    ActionItem {
        text: text.trim().to_owned(),
        owner,
    }
}

/// The lines of one part, as they stand in the document.
pub(super) fn lines(content: &SummaryContent, part: Part) -> Vec<String> {
    let lines: Vec<String> = match part {
        Part::Overview => content.overview.lines().map(Into::into).collect(),
        Part::KeyPoints => content.key_points.clone(),
        Part::Decisions => content.decisions.clone(),
        Part::ToDos => content.actions.iter().map(to_do).collect(),
    };
    let lines = lines.iter().map(|l| l.trim().replace('\n', " "));
    lines.filter(|l| !l.is_empty()).collect()
}

/// `names` are those of speakers and earlier owners.
pub(super) fn to_content(doc: &Value, names: &[String]) -> SummaryContent {
    let outline = outline(doc);
    let of = |part: Part| {
        let lines = outline.lines.iter().filter(move |l| l.part == part);
        lines.map(|l| l.text.trim().to_owned())
    };
    SummaryContent {
        overview: of(Part::Overview).collect::<Vec<_>>().join("\n"),
        key_points: of(Part::KeyPoints).collect(),
        decisions: of(Part::Decisions).collect(),
        actions: of(Part::ToDos).map(|l| action(&l, names)).collect(),
    }
}

pub(super) fn paragraph(text: &str) -> Value {
    json!({ "type": "paragraph", "content": [{ "type": "text", "text": text }] })
}

pub(super) fn heading(part: Part) -> Value {
    json!({ "type": "heading", "attrs": { "level": 2 },
            "content": [{ "type": "text", "text": part.title() }] })
}

pub(super) fn list(part: Part, lines: &[String]) -> Value {
    let (list, item) = match part {
        Part::ToDos => ("taskList", "taskItem"),
        _ => ("bulletList", "listItem"),
    };
    let items = lines.iter().map(|line| {
        let mut item = json!({ "type": item, "content": [paragraph(line)] });
        if part == Part::ToDos {
            item["attrs"] = json!({ "checked": false });
        }
        item
    });
    json!({ "type": list, "content": items.collect::<Vec<_>>() })
}

/// A summary as it is shown before anybody changes it.
pub(super) fn from_content(content: &SummaryContent) -> Value {
    let mut blocks: Vec<Value> = vec![];
    for part in Part::ALL {
        let lines = lines(content, part);
        if part == Part::Overview {
            blocks.extend(lines.iter().map(|l| paragraph(l)));
        } else if !lines.is_empty() {
            blocks.extend([heading(part), list(part, &lines)]);
        }
    }
    json!({ "type": "doc", "content": blocks })
}

pub(crate) fn content(summary: &Summary) -> SummaryContent {
    SummaryContent {
        overview: summary.overview.clone(),
        key_points: summary.key_points.clone(),
        decisions: summary.decisions.clone(),
        actions: summary.actions.clone(),
    }
}

/// The same summary, by the same model, with other words.
pub(crate) fn with_content(summary: &Summary, content: SummaryContent) -> Summary {
    Summary {
        overview: content.overview,
        key_points: content.key_points,
        decisions: content.decisions,
        actions: content.actions,
        at_ms: summary.at_ms,
        model: summary.model.clone(),
        outdated: summary.outdated,
    }
}
