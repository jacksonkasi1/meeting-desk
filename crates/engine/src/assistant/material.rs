//! Collects what an answer is made from, within what the model can read.

mod chapter;

use self::chapter::chapter;
pub use self::chapter::heading;
use super::running;
use super::sources::Piece;
use super::Mind;
use md_store::{FoundPassage, LibraryEntry};
use md_types::*;
use std::collections::{HashMap, HashSet};

/// A small model loses the thread beyond this.
const MOST_SMALL: u32 = 12_000;
/// More takes a minute or longer to read. The memory of the Mac may set a
/// lower limit.
const MOST_TOKENS: u32 = 24_000;
/// Reading holds up the live words, which share the graphics chip.
const MOST_BESIDE: u32 = 6000;
/// The same for a large model, which reads several times as slowly.
const MOST_BRIEF: u32 = 2500;
/// Meetings whose summaries are looked at, newest first.
const MOST_MEETINGS: usize = 40;
const MOST_PASSAGES: usize = 60;

/// The pieces of one meeting under its title.
struct Chapter {
    heading: String,
    /// Summary, notes and files: what is short and says most.
    written: Vec<Piece>,
    spoken: Vec<Piece>,
    /// Being recorded now, so the end matters most.
    draft: bool,
}

pub struct Material {
    pub text: String,
    pub pieces: Vec<Piece>,
    /// Not everything that was said could be read.
    pub partly: bool,
}

impl Material {
    pub fn meetings(&self) -> impl Iterator<Item = &str> {
        self.pieces.iter().map(|p| p.source.meeting_id.as_str())
    }
}

/// `words` find passages when not everything fits.
pub fn gather(
    mind: &mut Mind,
    entries: &[LibraryEntry],
    words: &mut dyn FnMut(&mut Mind) -> Result<Vec<String>>,
    room: u32,
) -> Result<Material> {
    let material = collect(mind, entries, words, room)?;
    mind.reads(material.meetings());
    Ok(material)
}

fn collect(
    mind: &mut Mind,
    entries: &[LibraryEntry],
    words: &mut dyn FnMut(&mut Mind) -> Result<Vec<String>>,
    room: u32,
) -> Result<Material> {
    let beside = mind.live.is_some_and(|l| l.running);
    let room = room.min(match beside {
        true if mind.has_to_be_brief() => MOST_BRIEF,
        true => MOST_BESIDE,
        false if mind.is_small() => MOST_SMALL,
        false => MOST_TOKENS,
    });
    if let [only] = entries {
        let chapter = chapter(mind, only, true)?;
        let whole = render(&[&chapter], None);
        if mind.count(&whole.text)? <= room {
            return Ok(whole);
        }
        let found = find(mind, entries, words)?;
        return fit(mind, &[chapter], &found, room);
    }
    let found = find(mind, entries, words)?;
    // Those where something was found, and then the newest.
    let hit: HashSet<&str> = found.iter().map(|f| f.meeting_id.as_str()).collect();
    let mut order: Vec<&LibraryEntry> = entries.iter().collect();
    order.sort_by_key(|e| !hit.contains(e.meeting_id.as_str()));
    let mut chapters = vec![];
    for entry in order.into_iter().take(MOST_MEETINGS) {
        mind.cancel.check()?;
        chapters.push(chapter(mind, entry, false)?);
    }
    let whole = render(&chapters.iter().collect::<Vec<_>>(), None);
    if mind.count(&whole.text)? <= room && entries.len() <= 3 {
        return Ok(whole);
    }
    fit(mind, &chapters, &found, room)
}

fn find(
    mind: &mut Mind,
    entries: &[LibraryEntry],
    words: &mut dyn FnMut(&mut Mind) -> Result<Vec<String>>,
) -> Result<Vec<FoundPassage>> {
    let words = words(mind)?;
    let ids: Vec<String> = entries.iter().map(|e| e.meeting_id.clone()).collect();
    let mut found = mind.store.find_passages(&ids, &words, MOST_PASSAGES)?;
    for id in &ids {
        if let Some(live) = running::draft(mind, id) {
            found.extend(running::find(live, &words));
        }
    }
    Ok(found)
}

/// Chooses the passages that fit the question best, and as many summaries as
/// there is room for.
fn fit(
    mind: &mut Mind,
    chapters: &[Chapter],
    found: &[FoundPassage],
    room: u32,
) -> Result<Material> {
    let mut score: HashMap<&str, f32> = HashMap::new();
    for f in found {
        *score.entry(&f.segment_id).or_default() += f.score;
    }
    let mut used = 0;
    let mut chosen: HashSet<(usize, bool, usize)> = HashSet::new();
    let mut headed = HashSet::new();
    let mut add = |mind: &mut Mind, at: (usize, bool, usize), most: u32| -> Result<bool> {
        let chapter = &chapters[at.0];
        let pieces = if at.1 {
            &chapter.written
        } else {
            &chapter.spoken
        };
        let Some(piece) = pieces.get(at.2) else {
            return Ok(true);
        };
        if chosen.contains(&at) {
            return Ok(true);
        }
        let mut cost = mind.count(&piece.text)? + 6;
        if !headed.contains(&at.0) {
            cost += mind.count(&chapter.heading)?;
        }
        if used + cost > most {
            return Ok(false);
        }
        used += cost;
        headed.insert(at.0);
        chosen.insert(at);
        Ok(true)
    };
    // The best passages may take half, with what was said just before and after.
    let mut best: Vec<((usize, usize), f32)> = vec![];
    for (c, chapter) in chapters.iter().enumerate() {
        for (p, piece) in chapter.spoken.iter().enumerate() {
            let scores = piece
                .segments
                .iter()
                .filter_map(|id| score.get(id.as_str()));
            let sum: f32 = scores.sum();
            if sum > 0.0 {
                best.push(((c, p), sum));
            }
        }
    }
    best.sort_by(|a, b| b.1.total_cmp(&a.1));
    for ((c, p), _) in &best {
        if !add(mind, (*c, false, *p), room / 2)? {
            break;
        }
    }
    for ((c, p), _) in best.iter().take(8) {
        for near in [p.wrapping_sub(1), p + 1] {
            add(mind, (*c, false, near), room / 2)?;
        }
    }
    for (c, chapter) in chapters.iter().enumerate().filter(|(_, c)| c.draft) {
        for p in (0..chapter.spoken.len()).rev() {
            if !add(mind, (c, false, p), room / 4 * 3)? {
                break;
            }
        }
    }
    // The summary of every meeting before the notes of any.
    let longest = chapters.iter().map(|c| c.written.len()).max().unwrap_or(0);
    'all: for i in 0..longest {
        for c in 0..chapters.len() {
            if !add(mind, (c, true, i), room / 10 * 9)? {
                break 'all;
            }
        }
    }
    // One long meeting without a summary still has a beginning, a middle and
    // an end.
    if let [only] = chapters {
        let count = only.spoken.len();
        for step in [16, 8, 4, 2, 1] {
            let wide = (count / 64).max(1) * step;
            for p in (0..count).step_by(wide) {
                add(mind, (0, false, p), room / 10 * 9)?;
            }
        }
    }
    let all: Vec<_> = chapters.iter().collect();
    Ok(render(&all, Some(&chosen)))
}

/// Numbers the pieces in the order they are read.
fn render(chapters: &[&Chapter], chosen: Option<&HashSet<(usize, bool, usize)>>) -> Material {
    let mut text = String::new();
    let mut pieces = vec![];
    let mut partly = false;
    for (c, chapter) in chapters.iter().enumerate() {
        let mut headed = false;
        for (written, list) in [(true, &chapter.written), (false, &chapter.spoken)] {
            for (p, piece) in list.iter().enumerate() {
                if chosen.is_some_and(|all| !all.contains(&(c, written, p))) {
                    partly = true;
                    continue;
                }
                if !std::mem::replace(&mut headed, true) {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(&chapter.heading);
                    text.push('\n');
                }
                let mut piece = piece.clone();
                piece.source.number = pieces.len() as u32 + 1;
                text.push_str(&format!("[{}] {}\n", piece.source.number, piece.text));
                pieces.push(piece);
            }
        }
    }
    Material {
        text: text.trim_end().to_owned(),
        pieces,
        partly,
    }
}

/// These pieces and no others.
pub fn numbered(heading: &str, pieces: Vec<Piece>) -> Material {
    render(
        &[&Chapter {
            heading: heading.into(),
            written: vec![],
            spoken: pieces,
            draft: true,
        }],
        None,
    )
}
