//! Corrects what the speech model misheard. Only words change, never what
//! was said: a correction that leads far away from the original is dropped.

use super::rewrite::{self, Wish};
use super::{say, swap, Mind, Question, Reply};
use crate::text::plain;
use md_types::*;

/// Passages proposed at once. More could not be checked by eye.
const MOST: usize = 20;

pub fn correct(mind: &mut Mind, q: &Question) -> Result<Reply> {
    let l = q.language;
    let Some(entry) = q.reach.target(&q.request) else {
        return Ok(Reply::text(say::which_meeting(l)));
    };
    let transcript = mind.store.transcript(&entry.meeting_id)?;
    if transcript.segments.is_empty() {
        return Ok(Reply::text(say::nothing_said(l)));
    }
    let ids = q.selection().map_or(&[][..], |s| &s.segment_ids);
    let selected: Vec<&Segment> = transcript
        .segments
        .iter()
        .filter(|s| ids.contains(&s.id))
        .collect();
    let among = if selected.is_empty() {
        transcript.segments.iter().collect()
    } else {
        selected.clone()
    };
    let all: Vec<_> = among.iter().map(|s| s.text.as_str()).collect();
    let mut changed: Vec<(&Segment, String)> = vec![];
    let all = all.join("\n");
    let misheard = || swap::misheard(&q.request, &all).filter(|_| !selected.is_empty());
    if let Some(swap) = swap::wanted(&q.request, &all).or_else(misheard) {
        changed.extend(among.iter().map(|s| (*s, swap.apply(&s.text))));
    } else if selected.is_empty() {
        return Ok(Reply::text(say::select_passage(l)));
    } else {
        let selected = &selected[..selected.len().min(MOST)];
        let texts: Vec<_> = selected.iter().map(|s| s.text.trim().to_owned()).collect();
        let names: Vec<_> = transcript.speakers.iter().map(|s| plain(&s.name)).collect();
        let hint = format!(
            "- These are passages of a transcript made by a computer, which may have misheard words. Correct only what is wrong, and keep the way people talk. Names of the speakers: {}.",
            names.join(", ")
        );
        let wish = Wish {
            request: &q.request,
            hint,
        };
        let Some(new) = rewrite::all(mind, &wish, &texts)? else {
            return Ok(Reply::text(say::not_understood(l)));
        };
        let near = selected
            .iter()
            .zip(new)
            .filter(|(s, new)| is_near(&s.text, new));
        changed.extend(near.map(|(s, new)| (*s, new)));
    }
    changed.retain(|(s, new)| s.text.trim() != new.trim());
    if changed.is_empty() {
        return Ok(Reply::text(say::nothing_to_change(l)));
    }
    let left = changed.len().saturating_sub(MOST);
    changed.truncate(MOST);
    let mut text = say::passages(l, changed.len());
    if left > 0 {
        text.push(' ');
        text.push_str(&say::passages_more(l, left));
    }
    let changes = changed
        .into_iter()
        .map(|(s, after)| ProposedChange::Passage {
            meeting_id: entry.meeting_id.clone(),
            meeting_title: entry.title.clone(),
            segment_id: s.id.clone(),
            start_ms: s.start_ms,
            before: s.text.clone(),
            after,
        });
    Ok(Reply::changes(text, changes.collect()))
}

/// Another length means that something was left out or added.
fn is_near(before: &str, after: &str) -> bool {
    let (old, new) = (before.chars().count(), after.chars().count());
    new * 10 >= old * 6 && new * 10 <= old * 16 + 200
}
