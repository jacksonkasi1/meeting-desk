//! What the window shows.

use super::kept::Kept;
use super::lock;
use super::parts::whole;
use super::saved::Saved;
use crate::{Event, Events};
use md_types::*;
use std::sync::{Arc, Mutex, OnceLock};

/// Where a listener writes its lines.
pub trait Lines {
    /// Replaces the line with the same id. An empty text removes it.
    fn line(&self, line: LiveLine);

    /// What was cut off the last word of a line that has ended.
    fn rest(&self, line: u32, text: &str);

    /// A line has its final words.
    fn said(&self, _line: Kept) {}

    /// Everything said in these lines, and in parts of them, was the person at
    /// the Mac.
    fn yours(&self, _lines: &[u32]) {}
}

pub struct Page {
    pub text: Arc<Mutex<LiveTranscript>>,
    pub events: Events,
    /// None once a model of this Mac has gone on for the service.
    pub kept: Arc<Mutex<Option<Vec<Kept>>>>,
    /// Set when the lines are to outlast the recording.
    pub saved: Arc<OnceLock<Saved>>,
}

impl Lines for Page {
    fn line(&self, line: LiveLine) {
        let mut text = lock(&self.text);
        if text.lines.contains(&line) {
            return;
        }
        text.lines.retain(|l| l.id != line.id);
        if !line.text.is_empty() {
            text.lines.push(line.clone());
        }
        self.send(&text, vec![line]);
    }

    fn rest(&self, line: u32, rest: &str) {
        let mut text = lock(&self.text);
        let last = text.lines.iter_mut().rev().find(|l| whole(l.id) == line);
        let Some(last) = last else { return };
        last.text.push_str(rest);
        let changed = last.clone();
        self.send(&text, vec![changed]);
        // Of that line, not of one that has ended since: both began together.
        let began = text.lines.iter().find(|l| whole(l.id) == line);
        let began = began.map(|l| l.start_ms);
        if let Some(kept) = lock(&self.kept).as_mut() {
            let own = kept.iter_mut().rev().find(|k| Some(k.start_ms) == began);
            if let Some(kept) = own {
                kept.text.push_str(rest);
            }
        }
    }

    fn said(&self, line: Kept) {
        if let Some(kept) = lock(&self.kept).as_mut() {
            kept.push(line);
        }
    }

    fn yours(&self, lines: &[u32]) {
        let mut text = lock(&self.text);
        let own = text.lines.iter().filter(|l| lines.contains(&whole(l.id)));
        let found: Vec<_> = own.map(|l| (l.id, LiveSpeaker::You)).collect();
        self.name(&mut text, &found);
    }
}

fn letters(text: &str) -> usize {
    text.chars().filter(|c| !c.is_whitespace()).count()
}

impl Page {
    pub fn state(&self, state: LiveState, message: Option<String>) {
        let mut text = lock(&self.text);
        if text.state == state && text.message == message {
            return;
        }
        text.state = state;
        text.message = message;
        self.send(&text, vec![]);
    }

    /// Divides a line whose parts, each from its start in ms, were said by
    /// different people. False if it is known whose line it is.
    pub fn divide(&self, id: u32, parts: Vec<(i64, String)>) -> bool {
        let mut text = lock(&self.text);
        let Some(at) = text.lines.iter().rposition(|l| l.id == id) else {
            return false;
        };
        let line = text.lines[at].clone();
        if line.speaker == Some(LiveSpeaker::You) {
            return false;
        }
        // The rest of a word may have come after the parts were made.
        let known: usize = parts.iter().map(|p| letters(&p.1)).sum();
        let mut parts = parts;
        if let Some((_, last)) = parts.last_mut() {
            let all = line.text.chars().filter(|c| !c.is_whitespace());
            last.extend(all.skip(known));
        }
        let parts: Vec<_> = (id..)
            .zip(parts)
            .map(|(id, (start_ms, text))| LiveLine {
                id,
                start_ms,
                text,
                ..line.clone()
            })
            .collect();
        text.lines.splice(at..=at, parts.iter().cloned());
        self.send(&text, parts);
        true
    }

    /// Sends lines again whose speaker is now known better. What the person
    /// at the Mac said stays theirs: the side is surer than a voice.
    pub fn speakers(&self, found: &[(u32, LiveSpeaker)]) {
        self.name(&mut lock(&self.text), found);
    }

    fn name(&self, text: &mut LiveTranscript, found: &[(u32, LiveSpeaker)]) {
        let mut changed = vec![];
        for (id, speaker) in found {
            // Corrections are mostly about what was just said.
            let line = text.lines.iter_mut().rev().find(|l| l.id == *id);
            if let Some(line) = line {
                if line.speaker != Some(LiveSpeaker::You) && line.speaker != Some(*speaker) {
                    line.speaker = Some(*speaker);
                    changed.push(line.clone());
                }
            }
        }
        if !changed.is_empty() {
            self.send(text, changed);
        }
    }

    /// Writes changed lines to the database when it is time. For the thread
    /// that listens, between two rounds.
    pub fn save_if_due(&self) {
        if let Some(saved) = self.saved.get() {
            saved.save_if_due(&self.text);
        }
    }

    fn send(&self, text: &LiveTranscript, lines: Vec<LiveLine>) {
        if let Some(saved) = self.saved.get() {
            saved.note(&lines);
        }
        (self.events)(Event::Live(LiveTranscript {
            meeting_id: text.meeting_id.clone(),
            state: text.state,
            message: text.message.clone(),
            lines,
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_of_a_line_is_kept_with_that_line_when_another_has_ended_since() {
        let page = Page {
            text: Arc::new(Mutex::new(LiveTranscript {
                meeting_id: String::new(),
                state: LiveState::On,
                message: None,
                lines: vec![],
            })),
            events: Arc::new(|_| {}),
            kept: Arc::new(Mutex::new(Some(vec![]))),
            saved: Arc::default(),
        };
        for (id, start_ms, text) in [(8, 1000, "The others"), (16, 4000, "Yes.")] {
            page.line(LiveLine {
                id,
                start_ms,
                text: text.into(),
                settled: true,
                speaker: None,
            });
            page.said(Kept {
                start_ms,
                end_ms: start_ms + 2000,
                text: text.into(),
                computer: id == 8,
            });
        }
        page.rest(8, " went on.");
        let kept = lock(&page.kept).clone().unwrap();
        let texts: Vec<_> = kept.iter().map(|k| k.text.as_str()).collect();
        assert_eq!(texts, ["The others went on.", "Yes."]);
        assert_eq!(lock(&page.text).lines[0].text, "The others went on.");
    }
}
