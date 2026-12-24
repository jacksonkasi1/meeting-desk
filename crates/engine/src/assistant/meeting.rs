//! Things done with whole meetings: summaries, transcribing again, deleting.

use super::kind::{asks_to_summarise, REMOVE, SUMMARY};
use super::{reference, say, Mind, Question, Reply};
use md_types::*;

/// Meetings summarised after one click.
const MOST: usize = 200;

pub fn act(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let r = &q.request;
    let l = q.language;
    if r.has(&[
        "transcribe",
        "transcription",
        "transcript",
        "உரைப்பதிவ",
        "ட்ரான்ஸ்கிரிப்ட்",
        "ट्रांसक्रिप्ट",
    ]) && !r.has(SUMMARY)
    {
        let Some(entry) = q.reach.target(r) else {
            return Ok(Reply::text(say::which_meeting(l)));
        };
        if !mind.store.audio_available(&entry.meeting_id)? {
            return Ok(Reply::text(say::no_audio(l)));
        }
        let change = ProposedChange::TranscribeAgain {
            meeting: reference(entry),
        };
        return Ok(Reply::change(say::can_transcribe(l, &entry.title), change));
    }
    // Only what the person's own words say leads here, never a guess.
    if r.has(REMOVE) || r.has(&["get rid"]) {
        let every = r.has(&[
            "all",
            "every",
            "meetings",
            "recordings",
            "எல்லா",
            "அனைத்து",
            "सभी",
            "सारी",
        ]);
        return Ok(match q.reach.target(r).filter(|_| !every) {
            Some(entry) => Reply::change(
                say::can_delete(l, &entry.title),
                ProposedChange::DeleteMeeting {
                    meeting: reference(entry),
                },
            ),
            None => Reply::text(say::delete_one_by_one(l)),
        });
    }
    if asks_to_summarise(r) || r.has(&["summar*"]) || r.has(SUMMARY) {
        return summarise(mind, q);
    }
    Ok(Reply::text(say::not_understood(l)))
}

fn summarise(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let r = &q.request;
    let l = q.language;
    let many = r.has(&[
        "all",
        "every",
        "each",
        "meetings",
        "missing",
        "எல்லா",
        "அனைத்து",
        "सभी",
        "सारी",
    ]);
    let entries = match (many, q.reach.target(r)) {
        (false, Some(entry)) => std::slice::from_ref(entry),
        _ if !q.reach.named.is_empty() => &q.reach.named,
        (true, _) => &q.reach.all,
        (false, None) => return Ok(Reply::text(say::which_meeting(l))),
    };
    let mut meetings = vec![];
    let mut silent = 0;
    for entry in entries {
        mind.cancel.check()?;
        let current = mind.store.summary(&entry.meeting_id)?.summary;
        // One that was asked for by itself is written again.
        if many && current.is_some_and(|s| !s.outdated) {
            continue;
        }
        if !crate::text::enough_words(&mind.store.transcript(&entry.meeting_id)?) {
            silent += 1;
            continue;
        }
        if meetings.len() < MOST {
            meetings.push(reference(entry));
        }
    }
    Ok(if meetings.is_empty() {
        Reply::text(if silent == entries.len() {
            say::nothing_said(l)
        } else {
            say::all_summarised(l)
        })
    } else {
        Reply::change(
            say::can_summarise(l, meetings.len()),
            ProposedChange::Summarise { meetings },
        )
    })
}
