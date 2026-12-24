//! A whole meeting as Markdown.

use crate::time::{clock, moment};
use md_store::Store;
use md_types::{Result, ReviewReason, Segment, Speaker, Summary, Transcript};
use std::collections::HashMap;
use std::fmt::Write;

pub(crate) const UNKNOWN: &str = "Unknown speaker";

/// Looks up who said a passage.
pub(crate) struct Names<'a>(HashMap<&'a str, &'a str>);

impl<'a> Names<'a> {
    pub fn new(speakers: &'a [Speaker]) -> Self {
        let names = speakers.iter().map(|s| (s.id.as_str(), s.name.as_str()));
        Self(names.collect())
    }

    pub fn of(&self, passage: &Segment) -> &'a str {
        let id = passage.speaker_id.as_deref();
        id.and_then(|id| self.0.get(id)).copied().unwrap_or(UNKNOWN)
    }
}

/// Why a passage may be wrong, in words.
pub(crate) fn doubts(passage: &Segment) -> Vec<&'static str> {
    let reasons = passage.review.iter().map(|reason| match reason {
        ReviewReason::Overlap => "several people spoke",
        ReviewReason::UncertainSpeaker => "speaker not certain",
        ReviewReason::LowConfidence => "words not certain",
        ReviewReason::PossibleDuplicate => "may be a repetition",
        ReviewReason::AudioGap => "sound is missing here",
        ReviewReason::Manual => "marked for checking",
    });
    reasons.collect()
}

pub(crate) fn summary(summary: &Summary) -> String {
    let mut out = summary.overview.trim().to_owned();
    let actions = summary.actions.iter().map(|a| match &a.owner {
        Some(owner) => format!("{} ({owner})", a.text),
        None => a.text.clone(),
    });
    for (title, points) in [
        ("Key points", summary.key_points.clone()),
        ("Decisions", summary.decisions.clone()),
        ("To-dos", actions.collect()),
    ] {
        if !points.is_empty() {
            let _ = write!(out, "\n\n### {title}\n");
            for point in points {
                let _ = write!(out, "\n- {point}");
            }
        }
    }
    out
}

/// The parts that are there, under headings.
pub(crate) fn meeting(store: &Store, transcript: &Transcript) -> Result<String> {
    let meeting = &transcript.meeting;
    let mut out = format!(
        "# {}\n\nDate: {}\nLength: {}\n",
        meeting.title,
        moment(meeting.created_at_ms),
        clock(meeting.duration_ms)
    );
    if let Some(written) = store.summary(&meeting.id)?.summary {
        let _ = write!(out, "\n## Summary\n\n{}\n", summary(&written));
    }
    let notes = store.notes_blocks(&meeting.id)?;
    if !notes.is_empty() {
        let _ = write!(out, "\n## Notes\n\n{}\n", notes.join("\n\n"));
    }
    if !transcript.segments.is_empty() {
        out.push_str("\n## Transcript\n");
    }
    let names = Names::new(&transcript.speakers);
    for passage in &transcript.segments {
        let doubts = doubts(passage);
        let doubts = match doubts.is_empty() {
            true => String::new(),
            false => format!(" ({})", doubts.join(", ")),
        };
        let (start, name) = (clock(passage.start_ms), names.of(passage));
        let _ = write!(out, "\n**{name}** {start}{doubts}\n{}\n", passage.text);
    }
    Ok(out)
}
