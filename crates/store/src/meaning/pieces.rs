//! Cuts what is known of a meeting into pieces to be found by their meaning:
//! long enough to hold a point with what led to it, short enough to be about
//! one thing.

use crate::error::R;
use crate::search::one_line;
use crate::transcript::{load_segments, load_speakers};
use crate::{notes, summaries};
use md_types::MeetingPart;
use rusqlite::Connection;

/// Words of one piece.
const WORDS: usize = 300;
/// Letters that count as a word where there are no spaces, or words are long.
const LETTERS: usize = 6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Piece {
    pub part: MeetingPart,
    /// Ids of segments, or numbers of blocks of the notes. None for a summary,
    /// which is meant as a whole.
    pub passages: Vec<String>,
    pub text: String,
}

impl Piece {
    /// The same for the same words of the same passages. FNV-1a, because it is
    /// kept and must not change with the compiler.
    pub fn digest(&self) -> i64 {
        let part = crate::db::name_of(&self.part);
        let fields = [part.as_str(), &self.text];
        let passages = self.passages.iter().map(String::as_str);
        let mut hash = 0xcbf2_9ce4_8422_2325u64;
        for field in fields.into_iter().chain(passages) {
            // A byte that no text has ends each of them.
            for byte in field.bytes().chain([0xff]) {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3);
            }
        }
        hash as i64
    }
}

fn size(text: &str) -> usize {
    let letters = text.chars().count().div_ceil(LETTERS);
    text.split_whitespace().count().max(letters)
}

/// What is never divided: a passage or a block, with who said it.
struct Bit {
    who: Option<String>,
    passage: String,
    text: String,
}

/// Turns stay whole unless one alone is too long for a piece.
fn cut(part: MeetingPart, bits: Vec<Bit>) -> Vec<Piece> {
    let mut turns: Vec<(usize, Vec<Bit>)> = vec![];
    for bit in bits {
        let words = size(&bit.text);
        match turns.last_mut() {
            Some((sum, turn)) if turn[0].who == bit.who && *sum + words <= WORDS => {
                *sum += words;
                turn.push(bit);
            }
            _ => turns.push((words, vec![bit])),
        }
    }
    let mut pieces: Vec<(usize, Piece)> = vec![];
    for (words, turn) in turns {
        let mut line = match &turn[0].who {
            Some(who) => format!("{who}:"),
            None => String::new(),
        };
        let mut passages = vec![];
        for bit in turn {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&bit.text);
            passages.push(bit.passage);
        }
        match pieces.last_mut() {
            Some((sum, piece)) if *sum + words <= WORDS => {
                *sum += words;
                piece.text.push('\n');
                piece.text.push_str(&line);
                piece.passages.extend(passages);
            }
            _ => pieces.push((
                words,
                Piece {
                    part,
                    passages,
                    text: line,
                },
            )),
        }
    }
    pieces.into_iter().map(|(_, piece)| piece).collect()
}

fn says_something(text: &str) -> bool {
    text.chars().any(char::is_alphanumeric)
}

/// Everything of a meeting that can be found, always cut in the same way.
pub(super) fn of(db: &Connection, meeting_id: &str) -> R<Vec<Piece>> {
    let speakers = load_speakers(db, meeting_id)?;
    let said = load_segments(db, meeting_id)?.into_iter();
    let said = said
        .filter(|s| says_something(&s.text))
        .map(|s| Bit {
            who: speakers
                .iter()
                .find(|p| Some(&p.id) == s.speaker_id.as_ref())
                .map(|p| p.name.clone()),
            passage: s.id,
            text: one_line(&s.text),
        })
        .collect();
    let mut pieces = cut(MeetingPart::Transcript, said);

    if let Some(kept) = summaries::load(db, meeting_id)? {
        let summary = kept.summary(db, meeting_id)?;
        let actions = summary.actions.iter().map(|a| match &a.owner {
            Some(owner) => format!("{owner}: {}", a.text),
            None => a.text.clone(),
        });
        let lines = [summary.overview.clone()]
            .into_iter()
            .chain(summary.decisions.iter().cloned())
            .chain(actions)
            .chain(summary.key_points.iter().cloned());
        let lines: Vec<String> = lines
            .map(|l| one_line(&l))
            .filter(|l| says_something(l))
            .collect();
        if !lines.is_empty() {
            // The title says what the points are about.
            let sql = "SELECT title FROM meetings WHERE id = ?1";
            let title: String = db.query_row(sql, [meeting_id], |r| r.get(0))?;
            let bits = lines.into_iter().map(|text| Bit {
                who: None,
                passage: String::new(),
                text,
            });
            for mut piece in cut(MeetingPart::Summary, bits.collect()) {
                piece.passages.clear();
                piece.text = format!("{title}\n{}", piece.text);
                pieces.push(piece);
            }
        }
    }

    let blocks = notes::blocks(db, meeting_id)?;
    let written = blocks.iter().enumerate();
    let written = written
        .filter(|(_, text)| says_something(text))
        .map(|(number, text)| Bit {
            who: None,
            passage: number.to_string(),
            text: one_line(text),
        });
    pieces.extend(cut(MeetingPart::Notes, written.collect()));
    Ok(pieces)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bit(who: &str, passage: usize, words: usize) -> Bit {
        Bit {
            who: Some(who.into()),
            passage: passage.to_string(),
            text: vec!["word"; words].join(" "),
        }
    }

    fn cut_up(bits: Vec<Bit>) -> Vec<Vec<String>> {
        let pieces = cut(MeetingPart::Transcript, bits);
        pieces.into_iter().map(|p| p.passages).collect()
    }

    #[test]
    fn pieces_end_where_the_speaker_changes() {
        // Asha's second turn would not fit any more, so all of it moves on.
        let bits = vec![
            bit("Asha", 0, 100),
            bit("Ravi", 1, 120),
            bit("Asha", 2, 60),
            bit("Asha", 3, 60),
        ];
        assert_eq!(cut_up(bits), [vec!["0", "1"], vec!["2", "3"]]);
    }

    #[test]
    fn a_long_turn_is_cut_between_passages_and_never_through_one() {
        let bits = vec![
            bit("Asha", 0, 200),
            bit("Asha", 1, 90),
            bit("Asha", 2, 200),
            bit("Asha", 3, 900),
            bit("Ravi", 4, 5),
        ];
        assert_eq!(
            cut_up(bits),
            [vec!["0", "1"], vec!["2"], vec!["3"], vec!["4"]]
        );
    }

    #[test]
    fn scripts_without_spaces_are_measured_by_their_letters() {
        let text = "会".repeat(1700);
        let bits = (0..2)
            .map(|n| Bit {
                who: None,
                passage: n.to_string(),
                text: text.clone(),
            })
            .collect();
        assert_eq!(cut_up(bits).len(), 2);
    }

    #[test]
    fn a_digest_tells_words_and_places_apart() {
        let piece = |text: &str, passages: &[&str]| {
            Piece {
                part: MeetingPart::Transcript,
                passages: passages.iter().map(|p| (*p).into()).collect(),
                text: text.into(),
            }
            .digest()
        };
        assert_eq!(piece("a", &["1"]), piece("a", &["1"]));
        assert_ne!(piece("a", &["1"]), piece("b", &["1"]));
        assert_ne!(piece("a", &["1", "2"]), piece("a", &["12"]));
    }
}
