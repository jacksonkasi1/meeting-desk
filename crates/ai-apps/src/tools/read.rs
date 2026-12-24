use super::{check_folder, cut, find, part, told, Part, Told, MAX_TEXT};
use crate::export::{self, doubts, Names};
use crate::time::{clock, day_start, moment};
use crate::Desk;
use md_store::Person;
use md_types::{
    Folder, LiveSpeaker, LiveState, Meeting, MeetingListItem, MeetingQuery, MeetingStatus,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Entries that are usual in one answer, and the most.
const ENTRIES: (usize, usize) = (25, 100);
const SHORT_ENTRIES: (usize, usize) = (200, 500);
const PASSAGES: (usize, usize) = (200, 1000);
const MAX_QUERY: usize = 200;
const MAX_SUMMARY: usize = 20_000;
const MAX_NOTES: usize = 40_000;

#[derive(Serialize)]
struct FolderLine {
    id: String,
    name: String,
    meetings: u32,
}

impl From<Folder> for FolderLine {
    fn from(f: Folder) -> Self {
        Self {
            id: f.id,
            name: f.name,
            meetings: f.meeting_count,
        }
    }
}

pub fn folders(desk: &dyn Desk, Part { offset, limit }: Part) -> Told {
    let all = desk.store().folders().map_err(told)?;
    Ok(part::<FolderLine>(
        "folders",
        all,
        offset,
        limit,
        SHORT_ENTRIES,
    ))
}

#[derive(Serialize)]
struct MeetingLine {
    id: String,
    title: String,
    date: String,
    length: String,
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    folder_id: Option<String>,
    /// Only in a search.
    #[serde(skip_serializing_if = "Option::is_none")]
    matches: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    excerpt: Option<String>,
}

impl From<Meeting> for MeetingLine {
    fn from(m: Meeting) -> Self {
        Self {
            date: moment(m.created_at_ms),
            length: clock(m.duration_ms),
            status: status(m.status),
            id: m.id,
            title: m.title,
            folder_id: m.folder_id,
            matches: None,
            excerpt: None,
        }
    }
}

impl From<MeetingListItem> for MeetingLine {
    fn from(item: MeetingListItem) -> Self {
        let found = item.match_count > 0;
        Self {
            matches: found.then_some(item.match_count),
            excerpt: item.match_excerpt,
            ..item.meeting.into()
        }
    }
}

fn status(status: MeetingStatus) -> &'static str {
    match status {
        MeetingStatus::Recording => "being recorded",
        MeetingStatus::Queued | MeetingStatus::Processing => "transcript not ready yet",
        MeetingStatus::Ready | MeetingStatus::NeedsReview => "transcribed, not reviewed",
        MeetingStatus::Completed => "reviewed",
        MeetingStatus::Failed | MeetingStatus::Cancelled | MeetingStatus::Interrupted => {
            "no complete transcript"
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Which {
    query: Option<String>,
    folder_id: Option<String>,
    from: Option<String>,
    to: Option<String>,
    #[serde(default)]
    offset: usize,
    limit: Option<usize>,
}

impl Which {
    fn look(self, desk: &dyn Desk) -> Told {
        if let Some(folder) = &self.folder_id {
            check_folder(desk, folder)?;
        }
        let day = |text: Option<String>, later| match text {
            None => Ok(None),
            Some(text) => day_start(&text, later)
                .map(Some)
                .ok_or_else(|| "Give days as YYYY-MM-DD.".to_owned()),
        };
        let query = MeetingQuery {
            text: self.query,
            from_ms: day(self.from, 0)?,
            // To the end of that day.
            to_ms: day(self.to, 1)?.map(|next| next - 1),
            folder_id: self.folder_id,
            ..Default::default()
        };
        let all = desk.store().list_meetings(&query).map_err(told)?;
        let (offset, limit) = (self.offset, self.limit);
        Ok(part::<MeetingLine>("meetings", all, offset, limit, ENTRIES))
    }
}

pub fn meetings(desk: &dyn Desk, which: Which) -> Told {
    if which.query.is_some() {
        return Err("Use the tool search to look for words.".into());
    }
    which.look(desk)
}

pub fn search(desk: &dyn Desk, which: Which) -> Told {
    let words = which.query.as_deref().unwrap_or_default().trim();
    if words.is_empty() || words.chars().count() > MAX_QUERY {
        return Err("Give a query of up to 200 characters.".into());
    }
    which.look(desk)
}

pub fn trash(desk: &dyn Desk, Part { offset, limit }: Part) -> Told {
    let all = desk.store().trash().map_err(told)?;
    let all = all.into_iter().map(|t| t.meeting).collect::<Vec<_>>();
    Ok(part::<MeetingLine>("meetings", all, offset, limit, ENTRIES))
}

#[derive(Serialize)]
struct PersonLine {
    name: String,
    meetings: u32,
}

impl From<Person> for PersonLine {
    fn from(p: Person) -> Self {
        Self {
            name: p.name,
            meetings: p.meeting_count,
        }
    }
}

pub fn people(desk: &dyn Desk, Part { offset, limit }: Part) -> Told {
    let all = desk.store().people().map_err(told)?;
    Ok(part::<PersonLine>(
        "people",
        all,
        offset,
        limit,
        SHORT_ENTRIES,
    ))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OneMeeting {
    meeting_id: String,
}

pub fn meeting(desk: &dyn Desk, OneMeeting { meeting_id }: OneMeeting) -> Told {
    let meeting = find(desk, &meeting_id)?;
    let store = desk.store();
    let folder = match &meeting.folder_id {
        None => None,
        Some(id) => store
            .folders()
            .map_err(told)?
            .into_iter()
            .find(|f| f.id == *id),
    };
    let people = store.meeting_overview(&meeting_id).map_err(told)?.speakers;
    let summary = store.summary(&meeting_id).map_err(told)?.summary;
    let notes = store.notes_blocks(&meeting_id).map_err(told)?.join("\n\n");

    let mut out = serde_json::to_value(MeetingLine::from(meeting))
        .map_err(|_| "The meeting could not be read.".to_owned())?;
    out["people"] = people.into();
    if let Some(folder) = folder {
        out["folder"] = folder.name.into();
    }
    let mut whole = true;
    if let Some(summary) = summary {
        let text = export::summary(&summary);
        let (start, all) = cut(&text, MAX_SUMMARY);
        out["summary"] = start.into();
        whole &= all;
        if summary.outdated {
            out["summary_note"] = "The transcript was changed after this summary.".into();
        }
    }
    if !notes.is_empty() {
        let (start, all) = cut(&notes, MAX_NOTES);
        out["notes"] = start.into();
        whole &= all;
    }
    if !whole {
        out["incomplete"] = "Too long for one answer. export_meeting gives all of it.".into();
    }
    Ok(out.to_string())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MeetingPart {
    meeting_id: String,
    #[serde(default)]
    offset: usize,
    limit: Option<usize>,
}

pub fn transcript(desk: &dyn Desk, which: MeetingPart) -> Told {
    find(desk, &which.meeting_id)?;
    let transcript = desk.store().transcript(&which.meeting_id).map_err(told)?;
    let names = Names::new(&transcript.speakers);
    let limit = which.limit.unwrap_or(PASSAGES.0).clamp(1, PASSAGES.1);
    let total = transcript.segments.len();
    let mut room = MAX_TEXT;
    let mut passages: Vec<Value> = vec![];
    for passage in transcript.segments.iter().skip(which.offset).take(limit) {
        let length = passage.text.chars().count();
        // At least one, or nobody could ever get past a long one.
        if length > room && !passages.is_empty() {
            break;
        }
        let (text, _) = cut(&passage.text, room);
        room -= length.min(room);
        let mut line = json!({
            "start": clock(passage.start_ms),
            "speaker": names.of(passage),
            "text": text,
        });
        let doubts = doubts(passage);
        if !doubts.is_empty() {
            line["check"] = doubts.into();
        }
        passages.push(line);
    }
    let end = which.offset.saturating_add(passages.len());
    let more = !passages.is_empty() && end < total;
    let mut out = json!({
        "title": transcript.meeting.title,
        "status": status(transcript.meeting.status),
        "passages": passages,
        "total": total,
    });
    if more {
        out["next_offset"] = end.into();
    }
    Ok(out.to_string())
}

/// Only the newest words when there are too many.
pub fn live(desk: &dyn Desk) -> Told {
    let Some(live) = desk.live() else {
        return Err("Nothing is being recorded at the moment, or there are no live words.".into());
    };
    let meeting = find(desk, &live.meeting_id)?;
    let mut room = MAX_TEXT;
    let mut lines: Vec<Value> = vec![];
    for line in live.lines.iter().rev().take(PASSAGES.1) {
        let length = line.text.chars().count();
        if length > room {
            break;
        }
        room -= length;
        let speaker = match line.speaker {
            None => export::UNKNOWN.to_owned(),
            Some(LiveSpeaker::You) => "The user".into(),
            Some(LiveSpeaker::Others) => "Others on the call".into(),
            Some(LiveSpeaker::Voice { number }) => format!("Voice {number}"),
        };
        lines.push(json!({
            "start": clock(line.start_ms),
            "speaker": speaker,
            "text": line.text,
            "still_being_said": !line.settled,
        }));
    }
    lines.reverse();
    let state = match live.state {
        LiveState::Starting => "starting",
        LiveState::On => "on",
        LiveState::Behind => "some speech is missing",
        LiveState::Off => "not available for this recording",
    };
    Ok(json!({
        "meeting_id": meeting.id,
        "title": meeting.title,
        "live_words": state,
        "only_the_newest": lines.len() < live.lines.len(),
        "lines": lines,
        "note": "A preview. Words and speakers can be wrong and are replaced after the recording.",
    })
    .to_string())
}

/// `offset` counts characters.
pub fn export(desk: &dyn Desk, which: MeetingPart) -> Told {
    find(desk, &which.meeting_id)?;
    let store = desk.store();
    let transcript = store.transcript(&which.meeting_id).map_err(told)?;
    let text = export::meeting(store, &transcript).map_err(told)?;
    let limit = which.limit.unwrap_or(MAX_TEXT).clamp(1, MAX_TEXT);
    let start = text
        .char_indices()
        .nth(which.offset)
        .map_or(text.len(), |(at, _)| at);
    let (shown, all) = cut(&text[start..], limit);
    let mut out = json!({ "markdown": shown });
    if !all {
        out["next_offset"] = (which.offset + limit).into();
    }
    Ok(out.to_string())
}
