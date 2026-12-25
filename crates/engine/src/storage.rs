//! What takes space on this Mac, and cleaning all of one kind at once.

use crate::{retention, Engine, Event};
use md_types::*;

/// What was asked to go, and what became of it.
#[derive(Default)]
struct Tally {
    cleaned: Cleaned,
    failure: Option<AppError>,
}

impl Tally {
    fn add(&mut self, result: Result<bool>) {
        match result {
            Ok(true) => self.cleaned.done += 1,
            Ok(false) => self.cleaned.left += 1,
            Err(e) => {
                self.cleaned.left += 1;
                self.failure = Some(e);
            }
        }
    }

    /// Once anything went, the counts say more than the last failure.
    fn result(self) -> Result<Cleaned> {
        match self.failure {
            Some(e) if self.cleaned.done == 0 => Err(e),
            _ => Ok(self.cleaned),
        }
    }
}

impl Engine {
    /// `models` come from whoever manages them.
    pub fn storage_report(&self, mut models: Vec<StoredModel>) -> Result<StorageReport> {
        let held = self.store.holdings()?;
        let index = self.search_index()?;
        // A drive that is away has no figures, but the rest still does.
        let (free_bytes, disk_bytes) = self.store.disk_space().unwrap_or_default();
        models.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
        Ok(StorageReport {
            disk_bytes,
            free_bytes,
            text: StoredText {
                bytes: self.store.sizes()?.database.saturating_sub(index.bytes),
                meetings: held.meetings,
                quick_notes: held.quick_notes,
            },
            audio: held.audio,
            trash: held.trash,
            index,
            models,
        })
    }

    /// Cleans all of one kind. One that cannot go does not keep the others.
    /// Fails only if nothing went and something failed.
    pub fn clean(&self, kind: StorageKind) -> Result<Cleaned> {
        match kind {
            StorageKind::Audio => self.clean_audio(),
            StorageKind::Meetings => self.clean_meetings(),
            StorageKind::Trash => self.clean_trash(),
            StorageKind::Index => self.clean_index(),
        }
    }

    fn clean_audio(&self) -> Result<Cleaned> {
        let mut tally = Tally::default();
        for id in self.store.transcribed_with_audio()? {
            tally.add(self.dispose_unless_used(&id));
        }
        if tally.cleaned.done > 0 {
            self.emit(Event::MeetingsChanged);
        }
        tally.result()
    }

    /// False when it is in use. Asked once more where no new work can start,
    /// because destroying the audio cannot be undone.
    pub(crate) fn dispose_unless_used(&self, id: &str) -> Result<bool> {
        if !self.store.audio_can_go(id)? {
            return Ok(false);
        }
        self.queue.without_work(id, || {
            let can_go = self.store.audio_can_go(id)?;
            if can_go {
                retention::dispose(&self.store, id)?;
            }
            Ok(can_go)
        })
    }

    fn clean_meetings(&self) -> Result<Cleaned> {
        let mut tally = Tally::default();
        for item in self.store.list_meetings(&MeetingQuery::default())? {
            // Also one whose recording was cut off and is still to be recovered.
            let recorded = item.meeting.status == MeetingStatus::Recording;
            tally.add(match recorded {
                true => Ok(false),
                false => self.trash_meeting(&item.meeting.id).map(|()| true),
            });
        }
        tally.result()
    }

    fn clean_trash(&self) -> Result<Cleaned> {
        let trashed = || -> Result<Vec<String>> {
            let all = self.store.trashed_meetings()?;
            Ok(all.into_iter().map(|m| m.id).collect())
        };
        let ids = trashed()?;
        let failure = self.delete_trashed(&ids).err();
        let now = trashed()?;
        let left = ids.iter().filter(|id| now.contains(id)).count() as u32;
        let tally = Tally {
            cleaned: Cleaned {
                done: ids.len() as u32 - left,
                left,
            },
            failure,
        };
        self.compact();
        tally.result()
    }

    fn clean_index(&self) -> Result<Cleaned> {
        let done = self.search_index()?.indexed;
        self.clear_search_index()?;
        self.compact();
        Ok(Cleaned { done, left: 0 })
    }

    /// Only a matter of space, so a failure is no news to anyone, and a
    /// recording is never made to wait for it.
    fn compact(&self) {
        if !self.is_busy() && self.store.compact().is_err() {
            log::warn!("the database could not be made smaller");
        }
    }
}
