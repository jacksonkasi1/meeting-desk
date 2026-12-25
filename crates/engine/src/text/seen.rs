//! Pictures of a person's notes that a summary is written with.

use crate::pictures;
use md_store::Store;
use md_types::*;

const RULES: &str = "

The pictures are from the notes that a person took on this meeting, such as a slide, a table or a whiteboard. Use what they show only where it clearly belongs to what was said.
";

#[derive(Default)]
pub(crate) struct Seen {
    pub pictures: Vec<PromptPicture>,
    /// A line for each one.
    lines: String,
}

impl Seen {
    /// Nothing for a model that cannot see.
    pub fn of(store: &Store, meeting_id: &str, model: &dyn TextProvider) -> Result<Self> {
        if !model.sees_pictures() {
            return Ok(Self::default());
        }
        let found = pictures::of_meeting(store, meeting_id)?;
        let (chosen, _) = pictures::choose(found, pictures::most(model), |_| 0);
        let mut seen = Self::default();
        for noted in chosen {
            seen.pictures.push(noted.load(store, noted.name())?);
            seen.lines.push_str(&format!("\n{}", noted.text()));
        }
        Ok(seen)
    }

    /// What the pictures, their lines and rules take of the room.
    pub fn tokens(&self) -> u32 {
        match self.pictures.len() {
            0 => 0,
            count => pictures::tokens(count) + 150 * count as u32 + 200,
        }
    }

    pub fn rules(&self) -> String {
        match self.pictures.is_empty() {
            true => String::new(),
            false => format!("{RULES}{}", pictures::RULE),
        }
    }

    /// Behind the material.
    pub fn names(&self) -> String {
        match self.pictures.is_empty() {
            true => String::new(),
            false => format!("\n<pictures>{}\n</pictures>", self.lines),
        }
    }
}
