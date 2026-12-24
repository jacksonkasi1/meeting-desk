//! The meeting being recorded now. Its words are a draft held in memory, with
//! guesses about who speaks, until the full transcript replaces them.

use super::kind::{is_vague, RECENT, TRANSLATE};
use super::material::{heading, numbered, Material};
use super::request::{appears, Request};
use super::sources::{cite, excerpt, Piece};
use super::{say, translate, Mind, Question, Reply, Step};
use crate::text::plain;
use md_store::{FoundPassage, LibraryEntry};
use md_types::*;

/// "What did I miss?" without a time.
const RECENT_MINUTES: i64 = 5;
/// Short turns of one person are one piece up to this length.
const PIECE: usize = 400;
/// Passages translated for one request. More takes minutes.
const MOST_TRANSLATED: usize = 25;
const MOST_BRIEF: usize = 10;
/// Words below which nothing is summed up.
const FEW: usize = 6;

#[derive(Debug, Clone)]
pub(crate) struct LiveWords {
    pub running: bool,
    pub words: LiveTranscript,
}

fn name(speaker: LiveSpeaker) -> String {
    match speaker {
        LiveSpeaker::You => "You".into(),
        LiveSpeaker::Others => "Others".into(),
        LiveSpeaker::Voice { number } => format!("Speaker {number}"),
    }
}

fn key(line: &LiveLine) -> String {
    format!("live {}", line.id)
}

/// The draft of this meeting, while there is nothing better.
pub fn draft<'a>(mind: &Mind<'a>, meeting: &str) -> Option<&'a LiveTranscript> {
    let live = mind.live.map(|l| &l.words)?;
    (live.meeting_id == meeting).then_some(live)
}

/// They name no passage, because none is stored yet.
pub fn spoken(live: &LiveTranscript, entry: &LibraryEntry) -> Vec<Piece> {
    let mut out: Vec<Piece> = vec![];
    let mut last = None;
    for line in &live.lines {
        let words = plain(&line.text);
        if words.is_empty() {
            continue;
        }
        let joins = last == Some(line.speaker);
        last = Some(line.speaker);
        if let Some(piece) = out
            .last_mut()
            .filter(|p| joins && p.text.len() + words.len() < PIECE)
        {
            piece.text.push(' ');
            piece.text.push_str(&words);
            piece.segments.push(key(line));
            continue;
        }
        let speaker = line.speaker.map(name);
        out.push(Piece {
            text: match &speaker {
                Some(name) => format!("{name}: {words}"),
                None => words,
            },
            source: AssistantSource {
                number: 0,
                meeting_id: entry.meeting_id.clone(),
                meeting_title: entry.title.clone(),
                part: MeetingPart::Transcript,
                segment_id: None,
                start_ms: Some(line.start_ms),
                speaker,
                excerpt: excerpt(&line.text),
            },
            segments: vec![key(line)],
        });
    }
    out
}

/// What the search of the database does for stored passages.
pub fn find(live: &LiveTranscript, words: &[String]) -> Vec<FoundPassage> {
    let score = |line: &LiveLine| words.iter().filter(|w| appears(w, &line.text)).count();
    let scored = live.lines.iter().map(|line| (line, score(line)));
    scored
        .filter(|(_, score)| *score > 0)
        .map(|(line, score)| FoundPassage {
            meeting_id: live.meeting_id.clone(),
            segment_id: key(line),
            score: score as f32,
        })
        .collect()
}

/// Whether only the end of the talk is meant.
pub fn is_recent(r: &Request) -> bool {
    let last = r.has(&["last", "past", "கடைசி", "கடந்த", "पिछले", "आखिरी"]);
    r.has(RECENT) || last && r.has(&["minute*", "mins", "நிமிட", "मिनट"])
}

/// "What is this?" beside a recording means what is being said.
pub fn wants_recent(q: &Question) -> bool {
    let vague = q.selection().is_none() && is_vague(&q.request);
    q.running.is_some() && q.selection().is_none() && (is_recent(&q.request) || vague)
}

fn said(pieces: &[Piece]) -> usize {
    let words = |p: &Piece| {
        let name = p.source.speaker.as_ref().map_or(0, |n| n.len() + 1);
        p.text[name..].split_whitespace().count()
    };
    pieces.iter().map(words).sum()
}

/// How long a list of what was said may be. Asked for more than there is, a
/// small model makes it up.
pub fn points(pieces: &[Piece]) -> &'static str {
    match said(pieces) {
        0..30 => "one short point",
        30..80 => "one or two short points",
        80..200 => "at most three short points",
        _ => "two to five short points",
    }
}

/// A few words are shown as they are: there is nothing to sum up.
pub fn hardly_anything(q: &Question, pieces: &[Piece]) -> Option<Reply> {
    if pieces.is_empty() || said(pieces) >= FEW {
        return None;
    }
    let lines: Vec<_> = pieces
        .iter()
        .map(|p| format!("- {} [{}]", p.text, p.source.number))
        .collect();
    let (text, sources) = cite(&lines.join("\n"), pieces);
    Some(Reply {
        text: format!("{}\n\n{text}", say::only_a_few_words(q.language)),
        sources,
        changes: vec![],
    })
}

/// "The last 10 minutes": the number right before the word.
fn minutes(r: &Request) -> i64 {
    let words: Vec<&str> = r.words().collect();
    let is_minute = |w: &str| ["min", "நிமிட", "मिनट"].iter().any(|m| w.starts_with(m));
    let said = words
        .windows(2)
        .find(|pair| is_minute(pair[1]))
        .and_then(|pair| pair[0].parse().ok());
    said.unwrap_or(RECENT_MINUTES).clamp(1, 24 * 60)
}

/// The end of the talk, when the request is about just that.
pub fn recent(mind: &mut Mind, q: &Question, room: u32) -> Result<Option<Material>> {
    let Some(entry) = q.running.as_ref().filter(|_| wants_recent(q)) else {
        return Ok(None);
    };
    let Some(live) = draft(mind, &entry.meeting_id) else {
        return Ok(None);
    };
    let mut pieces = spoken(live, entry);
    let end = live.lines.last().map_or(0, |l| l.start_ms);
    let from = end - minutes(&q.request) * 60_000;
    pieces.retain(|p| p.source.start_ms.is_some_and(|at| at >= from));
    mind.reads([entry.meeting_id.as_str()]);
    let mut used = mind.count(&heading(entry, true))?;
    let mut fits = 0;
    for piece in pieces.iter().rev() {
        used += mind.count(&piece.text)? + 6;
        if used > room {
            break;
        }
        fits += 1;
    }
    pieces.drain(..pieces.len() - fits);
    Ok(Some(numbered(&heading(entry, true), pieces)))
}

/// "Translate the last discussion into Tamil": piece by piece, which a small
/// model does best, with the sources set here.
pub fn translated(mind: &mut Mind, q: &Question) -> Result<Option<Reply>> {
    let Some(language) = q.request.wanted_language() else {
        return Ok(None);
    };
    if !q.request.has(TRANSLATE) || q.selection().is_some() {
        return Ok(None);
    }
    let Some(material) = recent(mind, q, u32::MAX)? else {
        return Ok(None);
    };
    let mut pieces = material.pieces;
    if pieces.is_empty() {
        return Ok(Some(Reply::text(say::nothing_heard(q.language))));
    }
    let most = match mind.has_to_be_brief() {
        true => MOST_BRIEF,
        false => MOST_TRANSLATED,
    };
    let left_out = pieces.len().saturating_sub(most);
    pieces.drain(..left_out);
    (mind.tell)(Step::Writing);
    let mut out = String::new();
    for piece in &pieces {
        let (who, words) = match &piece.source.speaker {
            Some(name) => (format!("**{name}:** "), piece.text[name.len() + 1..].trim()),
            None => (String::new(), piece.text.as_str()),
        };
        let new = translate::translate(mind, words, language)?;
        let new = new.as_deref().unwrap_or(words);
        out.push_str(&format!("- {who}{new} [{}]\n", piece.source.number));
        let (text, sources) = cite(out.trim(), &pieces);
        (mind.tell)(Step::SoFar(&text, &sources));
    }
    let (mut text, sources) = cite(out.trim(), &pieces);
    if left_out > 0 {
        text.push_str(&format!("\n\n{}", say::only_the_last(q.language, most)));
    }
    if language != "English" {
        text.push_str(&format!("\n\n{}", say::check_translation(q.language)));
    }
    Ok(Some(Reply {
        text,
        sources,
        changes: vec![],
    }))
}
