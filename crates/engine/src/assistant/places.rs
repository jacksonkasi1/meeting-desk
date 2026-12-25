//! Finds the place a person wants to see. Going there takes their click.

use super::chat::{search_words, translated_words};
use super::kind::{NOTES, SUMMARY, TRANSCRIPT};
use super::ranking::{asked_about, clearly_near};
use super::request::Request;
use super::scope::{best_title, says_this};
use super::{reference, say, Mind, Question, Reply};
use md_types::*;

pub fn open(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let place = match by_words(&q.request) {
        Some(place) => Some(place),
        None => find(mind, q)?,
    };
    Ok(match place {
        Some(place) => Reply::change(say::found_place(q.language), ProposedChange::Open { place }),
        None => Reply::text(say::no_place(q.language)),
    })
}

fn by_words(r: &Request) -> Option<AppPlace> {
    if r.has(&["ai models", "models", "model", "மாடல்", "मॉडल"]) {
        return Some(AppPlace::Models);
    }
    if r.has(&["settings", "preferences", "அமைப்புகள", "सेटिंग"]) {
        return Some(AppPlace::Settings);
    }
    if r.has(&["import*", "upload", "இறக்குமதி", "आयात"]) {
        return Some(AppPlace::Import);
    }
    if r.has(&[
        "start recording",
        "start a recording",
        "record a",
        "new recording",
        "record",
        "பதிவு செய்",
        "பதிவைத் தொடங்கு",
        "रिकॉर्डिंग शुरू",
        "रिकॉर्ड कर",
    ]) {
        return Some(AppPlace::Recording);
    }
    let last = r.words().last().unwrap_or_default();
    if r.has(&[
        "all meetings",
        "my meetings",
        "meetings page",
        "list of meetings",
        "meeting list",
    ]) || last == "meetings"
    {
        return Some(AppPlace::Meetings);
    }
    None
}

fn find(mind: &mut Mind, q: &Question) -> Result<Option<AppPlace>> {
    let r = &q.request;
    let folders = mind.store.folders()?;
    let named = folders.iter().filter(|f| r.gives(&f.name));
    let folder = named.max_by_key(|f| f.name.chars().count());
    let titled = best_title(&q.reach.all, r);
    if let Some(folder) =
        folder.filter(|_| titled.is_none() || r.has(&["folder*", "கோப்புறை", "फ़ोल्डर", "फोल्डर"]))
    {
        return Ok(Some(AppPlace::Folder {
            id: folder.id.clone(),
            name: folder.name.clone(),
        }));
    }
    let part = if r.has(SUMMARY) {
        Some(MeetingPart::Summary)
    } else if r.has(NOTES) {
        Some(MeetingPart::Notes)
    } else if r.has(TRANSCRIPT) {
        Some(MeetingPart::Transcript)
    } else {
        None
    };
    // "Where we talked about the rent" is a passage, not a title.
    let passage = r.has(&[
        "where",
        "part about",
        "moment",
        "passage",
        "spoke",
        "talk*",
        "said",
        "எங்கே",
        "பேசிய",
        "जहाँ",
        "जहां",
        "बात",
    ]);
    let meeting = |entry: &md_store::LibraryEntry, part, segment_id| AppPlace::Meeting {
        meeting: reference(entry),
        part,
        segment_id,
    };
    if !passage {
        let this = q
            .reach
            .this
            .as_ref()
            .filter(|_| says_this(r) || part.is_some() && titled.is_none());
        if let Some(entry) = this.or(titled) {
            return Ok(Some(meeting(entry, part, None)));
        }
    }
    let among = q.reach.to_read(r);
    let ids: Vec<_> = among.iter().map(|e| e.meeting_id.clone()).collect();
    let mut words = search_words(q);
    words.retain(|w| {
        ![
            "open", "take", "where", "part", "moment", "bring", "jump", "spoke",
        ]
        .contains(&w.as_str())
    });
    let mut found = mind.store.find_passages(&ids, &words, 1)?;
    if found.is_empty() {
        // Before the text model is asked for other words.
        let near = clearly_near(mind, &asked_about(q), &ids, MeetingPart::Transcript, 1);
        if let Some(near) = near.into_iter().next() {
            let entry = among.iter().find(|e| e.meeting_id == near.meeting_id);
            let first = near.passages.into_iter().next();
            return Ok(entry.map(|e| meeting(e, Some(MeetingPart::Transcript), first)));
        }
        let words = translated_words(mind, &r.text)?;
        found = mind.store.find_passages(&ids, &words, 1)?;
    }
    let found = found.pop().and_then(|f| {
        let entry = among.iter().find(|e| e.meeting_id == f.meeting_id)?;
        Some(meeting(
            entry,
            Some(MeetingPart::Transcript),
            Some(f.segment_id),
        ))
    });
    Ok(found.or_else(|| titled.map(|e| meeting(e, part, None))))
}
