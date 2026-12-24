//! Applies the configured audio and transcript retention periods, and empties
//! the Trash of what was in it for 30 days.

use crate::engine::Eraser;
use crate::{Event, Events};
use md_store::{Moment, Store};
use md_types::*;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const DAY_MS: i64 = 86_400_000;

/// Destroys a meeting's audio only after its saved transcript opens.
pub fn dispose(store: &Store, meeting_id: &str) -> Result<()> {
    store.verify_transcript(meeting_id, store.passage_count(meeting_id)?)?;
    store.dispose_audio(meeting_id)
}

/// Audio is never removed automatically on the strength of an empty
/// transcript: it may be the only record of what was said.
pub fn has_words(store: &Store, meeting_id: &str) -> Result<bool> {
    Ok(store.passage_count(meeting_id)? > 0)
}

/// Checks at launch and then hourly, until the returned guard is dropped.
pub(crate) fn spawn(store: Store, events: Events, eraser: Eraser) -> Sender<()> {
    let (guard, stopped) = channel();
    let run = move || loop {
        match sweep(&store, now_ms(), &|id| eraser.erase(id)) {
            Ok(true) => events(Event::MeetingsChanged),
            Ok(false) => {}
            Err(e) => events(Event::Notice(e)),
        }
        match sweep_trash(&store, &Moment::now(), &eraser) {
            Ok(true) => events(Event::MeetingsChanged),
            Ok(false) => {}
            Err(e) => events(Event::Notice(e)),
        }
        match sweep_dictations(&store, now_ms()) {
            Ok(true) => log::info!("old dictations were deleted"),
            Ok(false) => {}
            Err(e) => events(Event::Notice(e)),
        }
        if stopped.recv_timeout(Duration::from_secs(3600)) != Err(RecvTimeoutError::Timeout) {
            return;
        }
    };
    if std::thread::Builder::new()
        .name("retention".into())
        .spawn(run)
        .is_err()
    {
        log::error!("retention checks could not start");
    }
    guard
}

/// Also where the history was turned off and the person kept what is there.
fn sweep_dictations(store: &Store, now: i64) -> Result<bool> {
    let days = store.settings()?.transcript_retention_days;
    store.expire_dictations(now, days)
}

/// Deletes for good what was in the Trash for 30 days. One that cannot go now
/// does not keep the others, and is tried again next time.
pub(crate) fn sweep_trash(store: &Store, now: &Moment, eraser: &Eraser) -> Result<bool> {
    let mut changed = false;
    let mut failure = None;
    for id in store.expired_trash(now)? {
        match eraser.erase_trashed(&id) {
            Ok(()) => changed = true,
            // Restored or deleted a moment ago.
            Err(e) if e.code == ErrorCode::NotFound => {}
            Err(e) => failure = Some(e),
        }
    }
    failure.map_or(Ok(changed), Err)
}

/// Returns whether anything was removed. `erase` deletes a whole meeting. What
/// is in the Trash keeps its audio and words no longer than the rest.
pub(crate) fn sweep(store: &Store, now: i64, erase: &dyn Fn(&str) -> Result<()>) -> Result<bool> {
    let settings = store.settings()?;
    let audio_days = match settings.retention {
        RetentionPolicy::AfterSevenDays => Some(7),
        RetentionPolicy::AfterThirtyDays => Some(30),
        _ => None,
    };
    let mut changed = false;
    let mut failure = None;
    let listed = store.list_meetings(&MeetingQuery::default())?;
    let listed = listed.into_iter().map(|item| {
        let working = item.job.as_ref().is_some_and(|j| is_open(j.state));
        (item.meeting, working)
    });
    // Nothing works on those in the Trash.
    let trashed = store.trashed_meetings()?.into_iter().map(|m| (m, false));
    for (m, working) in listed.chain(trashed) {
        if m.status == MeetingStatus::Recording || working {
            continue;
        }
        let age = (now - m.created_at_ms) / DAY_MS;
        if settings
            .transcript_retention_days
            .is_some_and(|d| age >= i64::from(d.max(1)))
        {
            erase(&m.id)?;
            changed = true;
            continue;
        }
        let reviewed = m.status == MeetingStatus::Completed;
        let transcribed =
            reviewed || matches!(m.status, MeetingStatus::Ready | MeetingStatus::NeedsReview);
        let due = match (m.audio_state, settings.retention) {
            // The key is already gone; finish removing the files.
            (AudioState::DisposalFailed, _) => true,
            (AudioState::Available, RetentionPolicy::AfterReview) => reviewed,
            (AudioState::Available, RetentionPolicy::AfterTranscription) => {
                transcribed && (reviewed || has_words(store, &m.id)?)
            }
            (AudioState::Available, _) => transcribed && audio_days.is_some_and(|d| age >= d),
            _ => false,
        };
        if due {
            match dispose(store, &m.id) {
                Ok(()) => changed = true,
                Err(e) => failure = Some(e),
            }
        }
    }
    failure.map_or(Ok(changed), Err)
}

pub fn is_open(state: JobState) -> bool {
    !matches!(
        state,
        JobState::Completed | JobState::Failed | JobState::Cancelled
    )
}

pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}
