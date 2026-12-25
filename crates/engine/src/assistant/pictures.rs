//! Pictures in the notes as sources of an answer.

use super::material::{heading, Material};
use super::request::{words, Request};
use super::sources::Piece;
use super::{chat, say, Mind, Question, Reply};
use crate::pictures::{self, Noted};
use md_store::LibraryEntry;
use md_types::*;

/// Of up to this many meetings the pictures go along with every question.
const FEW: usize = 3;
/// Newest meetings whose notes are looked through when a question about a
/// picture names none.
const MOST_MEETINGS: usize = 40;

const NAMES: &[&str] = &[
    "picture*",
    "photo*",
    "image*",
    "screenshot*",
    "படம்",
    "படத்த",
    "ஸ்கிரீன்ஷாட்",
    "तस्वीर",
    "फोटो",
    "फ़ोटो",
    "चित्र",
    "स्क्रीनशॉट",
];
const LOOK: &[&str] = &[
    "show*",
    "see",
    "seen",
    "look*",
    "describe*",
    "explain*",
    "read",
    "written",
    "depict*",
];
/// "What is in the picture?", but not "Who sends the pictures?".
const IN: &[&str] = &["in", "on", "from"];
const WHICH: &[&str] = &["the", "this", "that", "my", "these", "those"];

/// Whether a request is clearly about what a picture shows.
pub fn is_asked(r: &Request) -> bool {
    if !r.has(NAMES) {
        return false;
    }
    if r.language() != "English" {
        return r.words().count() <= 8;
    }
    let all: Vec<&str> = r.words().collect();
    let is_named = |word: &str| Request::new(word).has(NAMES);
    let inside = all
        .windows(3)
        .any(|w| IN.contains(&w[0]) && WHICH.contains(&w[1]) && is_named(w[2]));
    inside || r.has(LOOK)
}

/// The number of "picture 2".
fn number(r: &Request) -> Option<usize> {
    let all: Vec<&str> = r.words().collect();
    let pairs = all.windows(2).filter(|w| Request::new(w[0]).has(NAMES));
    pairs.filter_map(|w| w[1].parse().ok()).next()
}

/// Those that go along with one question.
#[derive(Default)]
pub struct Along {
    chosen: Vec<Noted>,
    pub left_out: usize,
}

/// The pictures a question may be about.
fn candidates(mind: &Mind, q: &Question, entries: &[LibraryEntry]) -> Result<Vec<Noted>> {
    let of = |id: &str| pictures::of_meeting(mind.store, id);
    let mut found = vec![];
    if entries.len() <= FEW {
        for entry in entries {
            found.extend(of(&entry.meeting_id)?);
        }
        return Ok(found);
    }
    if !is_asked(&q.request) {
        return Ok(found);
    }
    // "The picture" is one of the meeting that is open.
    if let Some(this) = &q.reach.this {
        found = of(&this.meeting_id)?;
        if !found.is_empty() {
            return Ok(found);
        }
    }
    for entry in entries.iter().take(MOST_MEETINGS) {
        mind.cancel.check()?;
        found.extend(of(&entry.meeting_id)?);
    }
    // Pictures nobody meant are nobody's business.
    let only_one = |f: &[Noted]| f.iter().all(|n| n.meeting_id == f[0].meeting_id);
    if !only_one(&found) {
        let search = chat::search_words(q);
        found.retain(|n| shared(n, &search) > 0);
    }
    Ok(found)
}

/// Words of the question that stand around a picture.
fn shared(noted: &Noted, search: &[String]) -> usize {
    let around = words(&noted.around);
    search.iter().filter(|w| around.contains(w)).count()
}

/// None when the model cannot see or may not. Those the question is about
/// come before the others.
pub fn choose(mind: &Mind, q: &Question, entries: &[LibraryEntry]) -> Result<Along> {
    if !mind.may_see || !mind.model.sees_pictures() {
        return Ok(Along::default());
    }
    let found = candidates(mind, q, entries)?;
    let search = chat::search_words(q);
    let number = number(&q.request);
    let cursor = q.focus.as_ref().and_then(|f| {
        let block = f.notes_block?;
        Some((f.meeting_id.as_str(), block as usize))
    });
    let weight = |n: &Noted| {
        let named = number == Some(n.number);
        let near = cursor.is_some_and(|(id, block)| n.meeting_id == id && n.touches(block));
        usize::from(named) * 1000 + usize::from(near) * 100 + shared(n, &search)
    };
    let (chosen, left_out) = pictures::choose(found, pictures::most(mind.model), weight);
    Ok(Along { chosen, left_out })
}

impl Along {
    pub fn is_empty(&self) -> bool {
        self.chosen.is_empty()
    }

    /// What they and their lines take of the room for the material.
    pub fn tokens(&self) -> u32 {
        // A line has at most some hundred characters.
        pictures::tokens(self.chosen.len()) + 150 * self.chosen.len() as u32
    }

    /// Gives each one a number among the sources, and reads it.
    pub fn join(
        &self,
        mind: &mut Mind,
        entries: &[LibraryEntry],
        this: Option<&LibraryEntry>,
        material: &mut Material,
    ) -> Result<Vec<PromptPicture>> {
        let mut loaded = vec![];
        for noted in &self.chosen {
            let of = |e: &&LibraryEntry| e.meeting_id == noted.meeting_id;
            let Some(entry) = entries.iter().chain(this).find(of) else {
                continue;
            };
            let number = material.pieces.len() as u32 + 1;
            let source = AssistantSource {
                number,
                meeting_id: entry.meeting_id.clone(),
                meeting_title: entry.title.clone(),
                part: MeetingPart::Notes,
                segment_id: None,
                start_ms: None,
                speaker: None,
                excerpt: noted.name(),
            };
            // The pictures follow all other pieces, so each names its meeting.
            let head = heading(entry, false);
            let text = noted.text();
            let line = format!("[{number}] {text} (attached, belongs to {head})");
            if !material.text.is_empty() {
                material.text.push('\n');
            }
            material.text.push_str(&line);
            material.pieces.push(Piece {
                source,
                text,
                segments: vec![],
            });
            loaded.push(noted.load(mind.store, format!("[{number}] {}", noted.name()))?);
            mind.reads([noted.meeting_id.as_str()]);
        }
        Ok(loaded)
    }

    /// For the model, which would otherwise take them for all there are.
    pub fn missing(&self) -> String {
        match self.left_out {
            0 => String::new(),
            n => format!("Not attached, because of their number, size or kind: {n} more from the notes. Say so if the question needs them.\n"),
        }
    }
}

/// What to say when a question is about a picture nobody can look at.
pub fn unseen(mind: &Mind, q: &Question, entries: &[LibraryEntry]) -> Result<Option<Reply>> {
    let sees = mind.model.sees_pictures();
    if sees && mind.may_see || !is_asked(&q.request) || candidates(mind, q, entries)?.is_empty() {
        return Ok(None);
    }
    let text = match sees {
        true => say::pictures_not_allowed(q.language),
        false => say::pictures_unseen(q.language, &mind.model.descriptor().name),
    };
    Ok(Some(Reply::text(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_questions_about_what_a_picture_shows_count() {
        for text in [
            "What is in the picture?",
            "What does the screenshot show?",
            "Describe picture 2",
            "read the photo in my notes",
            "படத்தில் என்ன இருக்கிறது?",
            "तस्वीर में क्या है?",
        ] {
            assert!(is_asked(&Request::new(text)), "{text}");
        }
        for text in [
            "Who sends the pictures?",
            "Did we agree on a photographer?",
            "What was decided?",
            "Is the image campaign approved?",
        ] {
            assert!(!is_asked(&Request::new(text)), "{text}");
        }
        assert_eq!(number(&Request::new("Describe picture 2")), Some(2));
        assert_eq!(number(&Request::new("2 pictures")), None);
    }
}
