//! What can be read of one meeting, cut into numbered pieces.

use super::*;
use crate::assistant::sources::excerpt;
use crate::text::{day, plain};

/// Short turns of one person are one piece up to this many characters.
const PIECE: usize = 400;
/// Characters of one piece of notes or of a file.
const PART: usize = 1200;

pub fn chapter(mind: &mut Mind, entry: &LibraryEntry, whole: bool) -> Result<Chapter> {
    let id = &entry.meeting_id;
    let piece = |part, text: String| Piece {
        source: AssistantSource {
            number: 0,
            meeting_id: id.clone(),
            meeting_title: entry.title.clone(),
            part,
            segment_id: None,
            start_ms: None,
            speaker: None,
            excerpt: excerpt(text.split_once(": ").map_or(&text, |(_, t)| t)),
        },
        text,
        segments: vec![],
    };
    let mut written = vec![];
    let summary = mind.store.summary(id)?.summary;
    if summary.is_some() && mind.store.summary_document(id)?.edited {
        // With what a person added, wherever it stands.
        let blocks = mind.store.summary_blocks(id)?;
        for (text, _) in packed(blocks.iter().map(|b| plain(b)), PART) {
            written.push(piece(MeetingPart::Summary, format!("Summary: {text}")));
        }
    } else if let Some(summary) = summary {
        let list = |name: &str, items: Vec<String>| {
            let items: Vec<_> = items.iter().map(|i| plain(i)).collect();
            (!items.is_empty()).then(|| format!("{name}: {}", items.join("; ")))
        };
        let actions = summary.actions.iter().map(|a| match &a.owner {
            Some(owner) => format!("{owner}: {}", a.text),
            None => a.text.clone(),
        });
        let parts = [
            list("Summary", vec![summary.overview.clone()]),
            list("Decisions", summary.decisions.clone()),
            list("Action items", actions.collect()),
            list("Key points", summary.key_points.clone()),
        ];
        written.extend(
            parts
                .into_iter()
                .flatten()
                .map(|t| piece(MeetingPart::Summary, t)),
        );
    }
    let notes = mind.store.notes_blocks(id)?;
    for (text, blocks) in packed(
        notes.iter().map(|b| plain(b)),
        if whole { PART } else { PART / 2 },
    ) {
        let text = format!("Own notes: {text}");
        written.push(Piece {
            segments: blocks.iter().map(usize::to_string).collect(),
            ..piece(MeetingPart::Notes, text)
        });
    }
    for (name, text) in mind.store.attached_text(id)? {
        let lines = text.split("\n\n").map(plain).filter(|t| !t.is_empty());
        for (text, _) in packed(lines, PART)
            .into_iter()
            .take(if whole { 12 } else { 2 })
        {
            written.push(piece(
                MeetingPart::Notes,
                format!("File {}: {text}", plain(&name)),
            ));
        }
    }
    let mut spoken = spoken(&mind.store.transcript(id)?, entry);
    let live = running::draft(mind, id).filter(|_| spoken.is_empty());
    if let Some(live) = live {
        spoken = running::spoken(live, entry);
    }
    Ok(Chapter {
        heading: heading(entry, live.is_some()),
        draft: live.is_some(),
        written,
        spoken,
    })
}

pub fn heading(entry: &LibraryEntry, draft: bool) -> String {
    let heading = format!("## {} ({})", plain(&entry.title), day(entry.created_at_ms));
    if draft {
        format!("{heading}, still being recorded")
    } else {
        heading
    }
}

/// Joins short texts up to `most` characters, and cuts long ones. With the
/// numbers of the texts in each.
fn packed(texts: impl Iterator<Item = String>, most: usize) -> Vec<(String, Vec<usize>)> {
    let mut out: Vec<(String, Vec<usize>)> = vec![];
    for (number, text) in texts.enumerate().filter(|(_, t)| !t.is_empty()) {
        let length = text.chars().count();
        match out.last_mut() {
            Some((last, numbers)) if last.chars().count() + length < most => {
                last.push_str(" / ");
                last.push_str(&text);
                numbers.push(number);
            }
            _ => {
                let letters: Vec<char> = text.chars().collect();
                let cut = letters.chunks(most).map(String::from_iter);
                out.extend(cut.map(|part| (part, vec![number])));
            }
        }
    }
    out
}

/// Each piece points to the passage it begins with.
fn spoken(transcript: &Transcript, entry: &LibraryEntry) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    let mut last: Option<&Option<String>> = None;
    for s in &transcript.segments {
        let words = plain(&s.text);
        if words.is_empty() {
            continue;
        }
        let joins = last == Some(&s.speaker_id);
        last = Some(&s.speaker_id);
        if let Some(piece) = out
            .last_mut()
            .filter(|p| joins && p.text.len() + words.len() < PIECE)
        {
            piece.text.push(' ');
            piece.text.push_str(&words);
            piece.segments.push(s.id.clone());
            continue;
        }
        let speaker = transcript
            .speakers
            .iter()
            .find(|p| Some(&p.id) == s.speaker_id.as_ref());
        let speaker = speaker.map(|p| p.name.clone());
        let text = match &speaker {
            Some(name) => format!("{}: {words}", plain(name)),
            None => words.clone(),
        };
        out.push(Piece {
            source: AssistantSource {
                number: 0,
                meeting_id: entry.meeting_id.clone(),
                meeting_title: entry.title.clone(),
                part: MeetingPart::Transcript,
                segment_id: Some(s.id.clone()),
                start_ms: Some(s.start_ms),
                speaker,
                excerpt: excerpt(&s.text),
            },
            text,
            segments: vec![s.id.clone()],
        });
    }
    out
}
