//! Changes to a summary: all of it, the selected part, or single points. The
//! person sees the old and the new one side by side before anything happens.

mod edits;
mod lines;

use self::lines::{content, flat, joined, Line};
use super::kind::REMOVE;
use super::request::Request;
use super::rewrite::{self, Wish};
use super::{reference, say, swap, Mind, Question, Reply};
use md_store::LibraryEntry;
use md_types::*;

/// Requests about the summary as a whole. The rest is about single points.
const WHOLE: &[&str] = &[
    "translat*",
    "grammar",
    "spelling",
    "proofread",
    "typo*",
    "rewrite",
    "reword",
    "rephrase",
    "shorten",
    "shorter",
    "simplify",
    "simpler",
    "polish",
    "improve",
    "formal",
    "clearer",
    "தமிழில்",
    "மொழிபெயர்",
    "இலக்கண",
    "பிழை",
    "எளிமை",
    "சுருக்கமாக",
    "अनुवाद",
    "व्याकरण",
    "वर्तनी",
    "सरल",
    "छोटा",
];
const ONE_POINT: &[&str] = &[
    "first",
    "second",
    "third",
    "fourth",
    "last",
    "point about",
    "decision about",
    "action about",
    "point on",
    "முதல்",
    "இரண்டாவது",
    "மூன்றாவது",
    "கடைசி",
    "पहला",
    "पहले",
    "दूसरा",
    "दूसरे",
    "तीसरा",
    "आखिरी",
];

pub fn change(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let r = &q.request;
    let Some(entry) = q.reach.target(r) else {
        return Ok(Reply::text(say::which_meeting(q.language)));
    };
    let Some(summary) = mind.store.summary(&entry.meeting_id)?.summary else {
        return Ok(Reply::change(
            say::no_summary(q.language),
            ProposedChange::Summarise {
                meetings: vec![reference(entry)],
            },
        ));
    };
    let before = content(&summary);
    // "Shorter" means the proposal that is still open, and not the old text.
    // Another language is written from the saved one: a translation of a
    // translation adds up the mistakes of both.
    let start = open_proposal(q, entry)
        .filter(|_| r.wanted_language().is_none())
        .unwrap_or_else(|| before.clone());
    let lines = flat(&start);
    let selected = q
        .selection()
        .filter(|_| q.part() == Some(MeetingPart::Summary));
    let whole = selected.is_none();
    let changed = match selected {
        Some(selection) => match part(mind, q, &lines, &selection.text)? {
            Part::Lost => return Ok(Reply::text(say::selection_lost(q.language))),
            Part::Found(lines) => lines,
        },
        None => whole_or_points(mind, q, entry, &lines)?,
    };
    let Some(changed) = changed else {
        return Ok(Reply::text(say::not_understood(q.language)));
    };
    let after = joined(&changed);
    if after == before || after.overview.is_empty() && !before.overview.is_empty() {
        return Ok(Reply::text(say::nothing_to_change(q.language)));
    }
    let count = lines::changed(&before, &after);
    let mut text = say::summary_changed(q.language, count);
    if r.wanted_language().is_some_and(|l| l != "English") {
        let old = flat(&before);
        let stayed = flat(&after).iter().filter(|l| old.contains(l)).count();
        // What was not selected was not to be translated.
        if whole && stayed > 0 {
            text.push(' ');
            text.push_str(&say::not_translated(q.language, stayed));
        }
        text.push(' ');
        text.push_str(&say::check_translation(q.language));
    }
    Ok(Reply::change(
        text,
        ProposedChange::Summary {
            meeting_id: entry.meeting_id.clone(),
            meeting_title: entry.title.clone(),
            before,
            after,
        },
    ))
}

fn open_proposal(q: &Question, entry: &LibraryEntry) -> Option<SummaryContent> {
    let change = q.last()?.answer.changes.first()?;
    match &change.what {
        ProposedChange::Summary {
            meeting_id, after, ..
        } if *meeting_id == entry.meeting_id && change.state == ChangeState::Proposed => {
            Some(after.clone())
        }
        _ => None,
    }
}

fn whole_or_points(
    mind: &mut Mind,
    q: &Question,
    entry: &LibraryEntry,
    lines: &[Line],
) -> Result<Option<Vec<Line>>> {
    let r = &q.request;
    let all: String = lines
        .iter()
        .map(|l| format!("{} {}\n", l.text, l.owner.as_deref().unwrap_or("")))
        .collect();
    if let Some(swap) = swap::wanted(r, &all) {
        let mut out = lines.to_vec();
        for line in &mut out {
            line.text = swap.apply(&line.text);
            line.owner = line.owner.as_ref().map(|o| swap.apply(o));
        }
        return Ok(Some(out));
    }
    let whole = r.has(WHOLE) || r.wanted_language().is_some() && !r.has(super::kind::ADD);
    if whole && !r.has(ONE_POINT) && !r.has(REMOVE) {
        let texts: Vec<_> = lines.iter().map(|l| l.text.clone()).collect();
        let Some(new) = rewrite::all(mind, &wish(r, lines), &texts)? else {
            return Ok(None);
        };
        return Ok(Some(with_texts(lines, new)));
    }
    edits::edit(mind, q, entry, lines)
}

fn with_texts(lines: &[Line], texts: Vec<String>) -> Vec<Line> {
    let pairs = lines.iter().zip(texts);
    pairs
        .map(|(line, text)| Line {
            text,
            ..line.clone()
        })
        .collect()
}

fn wish<'a>(request: &'a Request, lines: &[Line]) -> Wish<'a> {
    let mut names: Vec<&str> = lines.iter().filter_map(|l| l.owner.as_deref()).collect();
    names.dedup();
    let hint = if names.is_empty() {
        String::new()
    } else {
        format!(
            "- Names of people here: {}.",
            crate::text::plain(&names.join(", "))
        )
    };
    Wish { request, hint }
}

enum Part {
    Lost,
    Found(Option<Vec<Line>>),
}

/// Only what was selected changes, even within a line.
fn part(mind: &mut Mind, q: &Question, lines: &[Line], selected: &str) -> Result<Part> {
    let tidy = |t: &str| t.split_whitespace().collect::<Vec<_>>().join(" ");
    let wanted = tidy(selected);
    let removes = q.request.has(REMOVE);
    let mut out = lines.to_vec();
    if let Some(line) = out.iter_mut().find(|l| tidy(&l.text).contains(&wanted)) {
        let text = tidy(&line.text);
        let new = if removes {
            Some(String::new())
        } else {
            let new = rewrite::all(
                mind,
                &wish(&q.request, lines),
                std::slice::from_ref(&wanted),
            )?;
            new.and_then(|mut n| n.pop())
        };
        let Some(new) = new else {
            return Ok(Part::Found(None));
        };
        line.text = tidy(&text.replacen(&wanted, &new, 1));
        return Ok(Part::Found(Some(out)));
    }
    // Several lines at once: those that are wholly in the selection.
    let inside: Vec<usize> = (0..out.len())
        .filter(|i| !out[*i].text.is_empty() && wanted.contains(&tidy(&out[*i].text)))
        .collect();
    if inside.is_empty() {
        return Ok(Part::Lost);
    }
    if removes {
        inside.iter().for_each(|i| out[*i].text.clear());
        return Ok(Part::Found(Some(out)));
    }
    let texts: Vec<_> = inside.iter().map(|i| out[*i].text.clone()).collect();
    let Some(new) = rewrite::all(mind, &wish(&q.request, lines), &texts)? else {
        return Ok(Part::Found(None));
    };
    for (i, text) in inside.into_iter().zip(new) {
        out[i].text = text;
    }
    Ok(Part::Found(Some(out)))
}
