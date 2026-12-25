//! Ties an answer to what it was made from. A model only writes numbers; what
//! they stand for, and when and by whom it was said, comes from here.

use super::request::words;
use md_types::*;
use std::collections::HashSet;

/// Characters shown of a source.
const EXCERPT: usize = 160;

/// One numbered piece of the material.
#[derive(Debug, Clone)]
pub struct Piece {
    pub source: AssistantSource,
    /// All of it, as the model reads it.
    pub text: String,
    /// The passages it consists of, if it was said, or the numbers of the
    /// blocks if it is from the notes.
    pub segments: Vec<String>,
}

pub fn excerpt(text: &str) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() <= EXCERPT {
        return text;
    }
    let cut: String = text.chars().take(EXCERPT).collect();
    let end = cut.rfind(' ').unwrap_or(cut.len());
    format!("{}…", &cut[..end])
}

/// Keeps the numbers that name a source, counted from 1 in the order they
/// appear, and removes all others. What comes first stays the same when more
/// text follows, so this also serves an answer that is still being written.
pub fn cite(text: &str, pieces: &[Piece]) -> (String, Vec<AssistantSource>) {
    let mut out = String::with_capacity(text.len());
    let mut used: Vec<AssistantSource> = vec![];
    let mut rest = text;
    while let Some(open) = rest.find(['[', '【']) {
        let width = rest[open..].chars().next().map_or(1, char::len_utf8);
        let inside = &rest[open + width..];
        out.push_str(&rest[..open]);
        let Some(close) = inside.find([']', '】']) else {
            // A number that is not finished yet, or never will be.
            if inside.chars().any(|c| !is_part_of_number(c)) {
                out.push_str(&rest[open..]);
            }
            rest = "";
            break;
        };
        let after = &inside[close + inside[close..].chars().next().map_or(1, char::len_utf8)..];
        match numbers(&inside[..close]) {
            // Not a reference, such as "[laughs]".
            None => out.push_str(&rest[open..rest.len() - after.len()]),
            Some(found) => {
                let mut last = vec![];
                for number in found {
                    let piece = pieces.iter().find(|p| p.source.number == number);
                    let Some(piece) = piece else { continue };
                    let at = used.iter().position(|s| same(s, &piece.source));
                    let new = at.unwrap_or_else(|| {
                        used.push(piece.source.clone());
                        used.len() - 1
                    }) + 1;
                    // Two old numbers may be the same place.
                    if !last.contains(&new) {
                        out.push_str(&format!("[{new}]"));
                        last.push(new);
                    }
                }
                if last.is_empty() && after.starts_with(['.', ',', ' ', '\n', ';', '।']) {
                    // No space is left before a full stop.
                    out.truncate(out.trim_end_matches(' ').len());
                }
            }
        }
        rest = after;
    }
    out.push_str(rest);
    for (i, source) in used.iter_mut().enumerate() {
        source.number = i as u32 + 1;
    }
    (out, used)
}

fn same(a: &AssistantSource, b: &AssistantSource) -> bool {
    (&a.meeting_id, a.part, &a.segment_id, &a.excerpt)
        == (&b.meeting_id, b.part, &b.segment_id, &b.excerpt)
}

fn is_part_of_number(c: char) -> bool {
    c.is_ascii_digit() || matches!(c, ',' | ' ' | '-' | '–')
}

/// "3", "3, 5" or "3-5".
fn numbers(text: &str) -> Option<Vec<u32>> {
    if text.trim().is_empty() || !text.chars().all(is_part_of_number) {
        return None;
    }
    let mut found = vec![];
    for part in text.split(',') {
        let mut ends = part.split(['-', '–']).map(|n| n.trim().parse::<u32>().ok());
        let from = ends.next()??;
        let to = ends.next().unwrap_or(Some(from))?;
        // A long range points nowhere.
        found.extend(from..=to.clamp(from, from.saturating_add(3)));
    }
    Some(found)
}

/// The numbers of a line, to put behind its translation.
pub fn marks(text: &str) -> String {
    let inside = text.split('[').skip(1).filter_map(|p| p.split_once(']'));
    let known = inside.filter(|(n, _)| numbers(n).is_some());
    known.map(|(n, _)| format!(" [{n}]")).collect()
}

pub fn without_numbers(text: &str) -> String {
    cite(text, &[]).0
}

/// Adds a number to a line that has none when one piece clearly holds what it
/// says. Small models often forget, and a reader wants to check.
pub fn attribute(text: &str, pieces: &[Piece]) -> String {
    let known: Vec<(HashSet<String>, u32)> = pieces
        .iter()
        .map(|p| (telling(&p.text), p.source.number))
        .collect();
    let line = |line: &str| {
        let body = line.trim_end();
        if body.is_empty() || body.starts_with('#') || body.contains('[') || body.ends_with(':') {
            return line.to_owned();
        }
        let said = telling(body);
        let best = known
            .iter()
            .map(|(words, number)| {
                let shared = said.intersection(words);
                let weight = |w: &String| match w.chars().filter(char::is_ascii_digit).count() {
                    // An amount ties a line to its source in any language.
                    4.. => 3,
                    _ => 1,
                };
                (shared.map(weight).sum::<usize>(), *number)
            })
            // The first of equals.
            .max_by_key(|(shared, number)| (*shared, u32::MAX - number));
        match best {
            Some((shared, number)) if shared >= 3 && shared * 5 >= said.len() * 2 => {
                format!("{body} [{number}]")
            }
            _ => format!("{body}{}", by_amount(&said, &known)),
        }
    };
    text.lines().map(line).collect::<Vec<_>>().join("\n")
}

/// A line put together from several places names each amount in one of them.
fn by_amount(said: &HashSet<String>, known: &[(HashSet<String>, u32)]) -> String {
    let long = |w: &&String| w.chars().filter(char::is_ascii_digit).count() > 3;
    let mut found: Vec<u32> = said
        .iter()
        .filter(long)
        // A year is in many places.
        .filter(|w| w.len() != 4)
        .filter_map(|w| known.iter().find(|(words, _)| words.contains(w)))
        .map(|(_, number)| *number)
        .collect();
    found.sort_unstable();
    found.dedup();
    found.truncate(3);
    found.iter().map(|n| format!(" [{n}]")).collect()
}

/// Words that say something: numbers and longer words.
fn telling(text: &str) -> HashSet<String> {
    let mut found: HashSet<String> = words(text).into_iter().collect();
    found.retain(|w| {
        w.chars().any(|c| c.is_ascii_digit())
            || w.chars().count() > 3 && !EMPTY.contains(&w.as_str())
    });
    // "2,50,000" is one amount and not three numbers.
    let bare = |w: &str| {
        w.trim_matches(|c: char| !c.is_ascii_digit())
            .replace(',', "")
    };
    let amounts = text.split_whitespace().filter(|w| w.contains(','));
    let whole = |w: &String| w.len() > 3 && w.chars().all(|c| c.is_ascii_digit());
    found.extend(amounts.map(bare).filter(whole));
    found
}

const EMPTY: &[&str] = &[
    "that", "this", "with", "from", "they", "will", "have", "been", "were", "what", "when",
    "there", "their", "which", "about", "would", "should", "could", "into", "also", "meeting",
];

#[cfg(test)]
mod tests {
    use super::*;

    pub fn piece(number: u32, text: &str) -> Piece {
        Piece {
            source: AssistantSource {
                number,
                meeting_id: "m".into(),
                meeting_title: "M".into(),
                part: MeetingPart::Transcript,
                segment_id: Some(format!("s{number}")),
                start_ms: Some(0),
                speaker: None,
                excerpt: excerpt(text),
            },
            text: text.into(),
            segments: vec![],
        }
    }

    #[test]
    fn numbers_are_checked_and_counted_from_one() {
        let pieces: Vec<_> = (1..=9).map(|n| piece(n, &format!("p{n}"))).collect();
        let (text, sources) = cite("A [7]. B [3, 7][99]. C [42]. D [laughs] [5-6]", &pieces);
        assert_eq!(text, "A [1]. B [2][1]. C. D [laughs] [3][4]");
        let ids: Vec<_> = sources
            .iter()
            .map(|s| s.segment_id.as_deref().unwrap())
            .collect();
        assert_eq!(ids, ["s7", "s3", "s5", "s6"]);
        assert_eq!(sources[1].number, 2);
        assert_eq!(cite("x 【2】 y", &pieces).0, "x [1] y");
    }

    #[test]
    fn an_answer_in_progress_keeps_its_numbers() {
        let pieces: Vec<_> = (1..=30).map(|n| piece(n, &format!("p{n}"))).collect();
        let whole = "First [21]. Then [4], and [21] once more.";
        let last = cite(whole, &pieces).0;
        for (end, _) in whole.char_indices() {
            let part = cite(&whole[..end], &pieces).0;
            assert!(last.starts_with(part.trim_end()), "{part}");
        }
        assert_eq!(cite("First [2", &pieces).0, "First ");
    }

    #[test]
    fn a_line_without_a_number_gets_one_only_when_it_is_clear() {
        let pieces = [
            piece(1, "Ravi: The generator arrives on 14 January in Coimbatore"),
            piece(2, "Asha: Lunch was good"),
        ];
        let text =
            "- The generator arrives on 14 January.\n- Everyone was happy with it.\nSee [2].";
        assert_eq!(
            attribute(text, &pieces),
            "- The generator arrives on 14 January. [1]\n- Everyone was happy with it.\nSee [2]."
        );
    }
}
