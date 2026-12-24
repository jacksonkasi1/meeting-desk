//! What the window shows.

use super::lock;
use super::parts::whole;
use crate::{Event, Events};
use md_types::*;
use std::sync::{Arc, Mutex};

/// Where a listener writes its lines.
pub trait Lines {
    /// Replaces the line with the same id. An empty text removes it.
    fn line(&self, line: LiveLine);

    /// Everything said in these lines, and in parts of them, was the person at
    /// the Mac.
    fn yours(&self, _lines: &[u32]) {}
}

pub struct Page {
    pub text: Arc<Mutex<LiveTranscript>>,
    pub events: Events,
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

    fn yours(&self, lines: &[u32]) {
        let mut text = lock(&self.text);
        let own = text.lines.iter().filter(|l| lines.contains(&whole(l.id)));
        let found: Vec<_> = own.map(|l| (l.id, LiveSpeaker::You)).collect();
        self.name(&mut text, &found);
    }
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

    fn send(&self, text: &LiveTranscript, lines: Vec<LiveLine>) {
        (self.events)(Event::Live(LiveTranscript {
            meeting_id: text.meeting_id.clone(),
            state: text.state,
            message: text.message.clone(),
            lines,
        }));
    }
}
