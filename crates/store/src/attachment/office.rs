//! Text of Word, PowerPoint and Excel files: XML in a ZIP archive. Written in
//! safe Rust, because these files come from other people.

use super::{Format, MAX_TEXT};
use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use std::io::{Cursor, Read};
use zip::ZipArchive;

/// Bytes of one part once unpacked, and of all together: a small archive can
/// unpack to any size.
const MAX_PART: u64 = 32 * 1024 * 1024;
const MAX_UNPACKED: u64 = 128 * 1024 * 1024;
const MAX_ENTRIES: usize = 10_000;
const MAX_PARTS: usize = 1000;

struct Package<'a> {
    archive: ZipArchive<Cursor<&'a [u8]>>,
    left: u64,
}

impl<'a> Package<'a> {
    fn open(data: &'a [u8]) -> Option<Self> {
        if !data.starts_with(b"PK\x03\x04") {
            return None;
        }
        let archive = ZipArchive::new(Cursor::new(data)).ok()?;
        (archive.len() <= MAX_ENTRIES).then_some(Self {
            archive,
            left: MAX_UNPACKED,
        })
    }

    fn part(&mut self, name: &str) -> Option<Vec<u8>> {
        let limit = self.left.min(MAX_PART);
        let mut out = vec![];
        let file = self.archive.by_name(name).ok()?;
        file.take(limit + 1).read_to_end(&mut out).ok()?;
        if out.len() as u64 > limit {
            return None;
        }
        self.left -= out.len() as u64;
        Some(out)
    }

    /// Names like "ppt/slides/slide12.xml", in the order of their numbers.
    fn numbered(&self, start: &str) -> Vec<String> {
        let mut found: Vec<(u32, String)> = self
            .archive
            .file_names()
            .filter_map(|name| {
                let name = name.ok()?;
                let number = name.strip_prefix(start)?.strip_suffix(".xml")?;
                Some((number.parse().ok()?, name.to_string()))
            })
            .collect();
        found.sort_unstable();
        found.truncate(MAX_PARTS);
        found.into_iter().map(|f| f.1).collect()
    }
}

pub(super) fn format(data: &[u8]) -> Option<Format> {
    let package = Package::open(data)?;
    let has = |name| package.archive.index_for_name(name).is_some();
    if has("word/document.xml") {
        Some(Format::Word)
    } else if has("ppt/presentation.xml") {
        Some(Format::Slides)
    } else if has("xl/workbook.xml") {
        Some(Format::Sheets)
    } else {
        None
    }
}

pub(super) fn text(format: Format, data: &[u8]) -> Option<String> {
    let mut package = Package::open(data)?;
    match format {
        Format::Word => {
            let mut out = String::new();
            for part in ["word/document.xml", "word/footnotes.xml"] {
                if let Some(xml) = package.part(part) {
                    paragraphs(&xml, &mut out);
                }
            }
            Some(out)
        }
        Format::Slides => {
            let mut out = String::new();
            for start in ["ppt/slides/slide", "ppt/notesSlides/notesSlide"] {
                for part in package.numbered(start) {
                    paragraphs(&package.part(&part)?, &mut out);
                    out.push('\n');
                }
            }
            Some(out)
        }
        Format::Sheets => sheets(&mut package),
        _ => None,
    }
}

/// Calls `on` with each event and the text of character data. Stops at the
/// first fault: what was read until then is kept.
fn read(xml: &[u8], mut on: impl FnMut(Node) -> bool) {
    let mut reader = Reader::from_reader(xml);
    loop {
        let go_on = match reader.read_event() {
            Ok(Event::Start(e)) => on(Node::Start(&e)),
            Ok(Event::Empty(e)) => on(Node::Start(&e)) && on(Node::End(e.local_name().as_ref())),
            Ok(Event::End(e)) => on(Node::End(e.local_name().as_ref())),
            Ok(Event::Text(e)) => on(Node::Text(&e)),
            // Only the entities of XML itself: a file cannot define its own.
            Ok(Event::GeneralRef(e)) => match e.resolve_char_ref() {
                Ok(Some(c)) => on(Node::Text(c.encode_utf8(&mut [0; 4]))),
                _ => on(Node::Text(match &*e {
                    "amp" => "&",
                    "lt" => "<",
                    "gt" => ">",
                    "quot" => "\"",
                    "apos" => "'",
                    _ => "",
                })),
            },
            Ok(Event::Eof) | Err(_) => false,
            Ok(_) => true,
        };
        if !go_on {
            return;
        }
    }
}

enum Node<'a> {
    Start(&'a BytesStart<'a>),
    End(&'a str),
    Text(&'a str),
}

/// Word and PowerPoint both keep words in `t` inside a paragraph `p`.
fn paragraphs(xml: &[u8], out: &mut String) {
    let mut in_text = false;
    // `tabs` lists where tabs stop, and `Fallback` says something once more
    // for old programs.
    let mut ignored = 0;
    // Where the open cells begin. A table can be inside a cell of another.
    let mut open_cells: Vec<usize> = vec![];
    read(xml, |node| {
        match node {
            Node::Start(e) if matches!(e.local_name().as_ref(), "tabs" | "Fallback") => {
                ignored += 1;
            }
            Node::End("tabs" | "Fallback") => ignored -= 1,
            _ if ignored > 0 => {}
            Node::Start(e) => match e.local_name().as_ref() {
                "t" => in_text = true,
                "tc" => open_cells.push(out.len()),
                "tab" => out.push('\t'),
                "br" | "cr" => out.push('\n'),
                _ => {}
            },
            Node::End("t") => in_text = false,
            Node::End("p") => out.push('\n'),
            // Cells of one row stay beside each other, and an empty one takes
            // nothing from the row before it.
            Node::End("tc") => {
                let start = open_cells.pop().unwrap_or_default();
                out.truncate(out.trim_end_matches('\n').len().max(start));
                out.push('\t');
            }
            Node::End("tr") => out.push('\n'),
            Node::Text(text) if in_text => out.push_str(text),
            _ => {}
        }
        out.len() <= MAX_TEXT * 4
    });
}

fn sheets(package: &mut Package) -> Option<String> {
    let shared = package
        .part("xl/sharedStrings.xml")
        .map(|xml| shared_texts(&xml))
        .unwrap_or_default();
    let mut out = String::new();
    for part in package.numbered("xl/worksheets/sheet") {
        cells(&package.part(&part)?, &shared, &mut out);
        out.push('\n');
    }
    Some(out)
}

fn shared_texts(xml: &[u8]) -> Vec<String> {
    let mut texts = vec![];
    let mut current = String::new();
    let mut in_text = false;
    read(xml, |node| {
        match node {
            Node::Start(e) => in_text = e.local_name().as_ref() == "t",
            Node::End("t") => in_text = false,
            Node::End("si") => texts.push(std::mem::take(&mut current)),
            Node::Text(text) if in_text => current.push_str(text),
            _ => {}
        }
        true
    });
    texts
}

/// One line for each row, its values divided by tabs.
fn cells(xml: &[u8], shared: &[String], out: &mut String) {
    let mut is_shared = false;
    let mut in_value = false;
    let mut value = String::new();
    read(xml, |node| {
        match node {
            Node::Start(e) => match e.local_name().as_ref() {
                "c" => {
                    is_shared = e
                        .try_get_attribute("t")
                        .ok()
                        .flatten()
                        .is_some_and(|a| &*a.value == "s");
                }
                "v" | "t" => in_value = true,
                _ => {}
            },
            Node::End("v" | "t") => in_value = false,
            Node::End("c") => {
                let found = std::mem::take(&mut value);
                let text = if is_shared {
                    found
                        .trim()
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| shared.get(i))
                } else {
                    Some(&found)
                };
                if let Some(text) = text.filter(|t| !t.is_empty()) {
                    out.push_str(text);
                    out.push('\t');
                }
            }
            Node::End("row") => out.push('\n'),
            Node::Text(text) if in_value => value.push_str(text),
            _ => {}
        }
        // One long text can be named by any number of cells.
        out.len() <= MAX_TEXT * 4
    });
}
