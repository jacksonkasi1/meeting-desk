//! Fits what was said into what a model can read at once.

use super::plain;
use md_types::*;

/// Characters of one line. A long speech becomes several lines.
const LINE: usize = 500;
/// Characters counted at once. Counting every line would be slow.
const GROUP: usize = 4000;

/// "Name: words" for every turn. Without known speakers only the words.
pub fn spoken_lines(transcript: &Transcript) -> Vec<String> {
    let name = |id: &Option<String>| {
        let speaker = transcript
            .speakers
            .iter()
            .find(|s| Some(&s.id) == id.as_ref());
        speaker.map_or_else(|| "Unknown".to_owned(), |s| plain(&s.name))
    };
    let mut lines: Vec<String> = vec![];
    let mut last: Option<&Option<String>> = None;
    for segment in &transcript.segments {
        let prefix = if transcript.speakers.is_empty() {
            String::new()
        } else {
            format!("{}: ", name(&segment.speaker_id))
        };
        let mut joins = last == Some(&segment.speaker_id);
        for word in plain(&segment.text).split(' ').flat_map(short) {
            let length = word.chars().count();
            match lines.last_mut() {
                Some(line) if joins && line.chars().count() + length < LINE => {
                    line.push(' ');
                    line.push_str(&word);
                }
                _ => lines.push(format!("{prefix}{word}")),
            }
            joins = true;
            last = Some(&segment.speaker_id);
        }
    }
    lines
}

/// Some languages have no spaces, so a "word" may be a whole speech.
fn short(word: &str) -> Vec<String> {
    let letters: Vec<char> = word.chars().collect();
    letters.chunks(LINE / 2).map(String::from_iter).collect()
}

/// Joins the lines into as few parts of at most `room` tokens as possible.
pub fn parts(
    model: &mut dyn TextProvider,
    lines: &[String],
    room: u32,
    cancel: &CancelToken,
) -> Result<Vec<String>> {
    let mut parts: Vec<String> = vec![];
    let mut used = 0;
    let mut add = |text: String, tokens: u32| match parts.last_mut() {
        Some(part) if used + tokens <= room => {
            part.push('\n');
            part.push_str(&text);
            used += tokens;
        }
        _ => {
            parts.push(text);
            used = tokens;
        }
    };
    let mut start = 0;
    while start < lines.len() {
        let mut length = 0;
        let fitting = lines[start..]
            .iter()
            .take_while(|line| {
                length += line.chars().count() + 1;
                length <= GROUP
            })
            .count();
        let mut end = start + fitting.max(1);
        loop {
            cancel.check()?;
            let text = lines[start..end].join("\n");
            // One more for the line break that joins it to the others.
            let tokens = model.count_tokens(&text, cancel)? + 1;
            if tokens <= room || end - start == 1 {
                add(text, tokens);
                break;
            }
            end = start + (end - start) / 2;
        }
        start = end;
    }
    Ok(parts)
}
