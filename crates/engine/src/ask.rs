//! Conversations with the Assistant, and what becomes of its proposals.

use crate::{Engine, Event};
use md_types::*;
use std::sync::{MutexGuard, PoisonError};

impl Engine {
    pub fn conversations(&self) -> Result<Vec<ConversationInfo>> {
        self.store.conversations()
    }

    pub fn conversation(&self, id: &str) -> Result<Conversation> {
        self.store.conversation(id)
    }

    /// Returns at once. The answer follows in events.
    pub fn ask_assistant(&self, ask: &AssistantAsk) -> Result<Conversation> {
        self.writer.ask_assistant(ask)
    }

    /// Answers again in the place of an answer that failed or was stopped.
    pub fn retry_assistant(&self, message_id: &str) -> Result<Conversation> {
        self.writer.retry_assistant(message_id)
    }

    pub fn stop_assistant(&self, conversation_id: &str) -> Result<()> {
        self.writer.stop_assistant(conversation_id)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<()> {
        self.store.rename_conversation(id, title)?;
        self.emit(Event::AssistantChanged(id.into()));
        Ok(())
    }

    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        self.writer.stop_assistant(id)?;
        self.store.delete_conversation(id)?;
        self.emit(Event::AssistantChanged(id.into()));
        Ok(())
    }

    /// Makes a proposed change. What only the window can do is refused.
    pub fn apply_assistant_change(
        &self,
        message_id: &str,
        change_id: &str,
        skip: &[u32],
    ) -> Result<AssistantChange> {
        let _applying = self.applying();
        let (conversation, change) = self.proposal(message_id, change_id)?;
        let open = matches!(change.state, ChangeState::Proposed | ChangeState::Undone);
        let applied = match &change.what {
            ProposedChange::Summarise { meetings } if open => {
                self.summarise_these(meetings)?;
                self.done(message_id, change_id)?
            }
            ProposedChange::TranscribeAgain { meeting } if open => {
                self.enqueue(&meeting.meeting_id)?;
                self.done(message_id, change_id)?
            }
            _ => self.store.apply_change(message_id, change_id, skip)?,
        };
        self.announce(&conversation, &applied.what)?;
        Ok(applied)
    }

    pub fn undo_assistant_change(
        &self,
        message_id: &str,
        change_id: &str,
    ) -> Result<AssistantChange> {
        let (conversation, _) = self.proposal(message_id, change_id)?;
        let undone = self.store.undo_change(message_id, change_id)?;
        self.announce(&conversation, &undone.what)?;
        Ok(undone)
    }

    pub fn reject_assistant_change(
        &self,
        message_id: &str,
        change_id: &str,
    ) -> Result<AssistantChange> {
        self.settle_assistant_change(message_id, change_id, ChangeState::Rejected, None)
    }

    /// Notes what became of a change that the window made itself.
    pub fn settle_assistant_change(
        &self,
        message_id: &str,
        change_id: &str,
        state: ChangeState,
        notes: Option<&NotesUndo>,
    ) -> Result<AssistantChange> {
        let _applying = self.applying();
        let (conversation, _) = self.proposal(message_id, change_id)?;
        let settled = self
            .store
            .settle_change(message_id, change_id, state, notes)?;
        self.emit(Event::AssistantChanged(conversation));
        Ok(settled)
    }

    pub fn notes_change_undo(&self, message_id: &str, change_id: &str) -> Result<NotesUndo> {
        self.store.notes_change_undo(message_id, change_id)
    }

    fn applying(&self) -> MutexGuard<'_, ()> {
        self.applying.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The conversation a change is in, and the change.
    fn proposal(&self, message_id: &str, change_id: &str) -> Result<(String, AssistantChange)> {
        let gone = || AppError::new(ErrorCode::NotFound, "This change no longer exists.");
        let ask = self.store.question_of(message_id)?;
        let id = ask.conversation_id.ok_or_else(gone)?;
        let messages = self.store.conversation(&id)?.messages;
        let mut changes = messages
            .into_iter()
            .filter(|m| m.id == message_id)
            .flat_map(|m| m.changes);
        let change = changes.find(|c| c.id == change_id).ok_or_else(gone)?;
        Ok((id, change))
    }

    fn done(&self, message_id: &str, change_id: &str) -> Result<AssistantChange> {
        self.store
            .settle_change(message_id, change_id, ChangeState::Applied, None)
    }

    /// One meeting that cannot be summarised any more does not keep the others
    /// from it. The reason is told when none can.
    fn summarise_these(&self, meetings: &[MeetingRef]) -> Result<()> {
        let mut trouble = None;
        let mut any = false;
        for meeting in meetings {
            match self.summarise(&meeting.meeting_id) {
                Ok(()) => any = true,
                Err(e) => trouble = trouble.or(Some(e)),
            }
        }
        match trouble {
            Some(e) if !any => Err(e),
            _ => Ok(()),
        }
    }

    fn announce(&self, conversation: &str, what: &ProposedChange) -> Result<()> {
        use ProposedChange::*;
        match what {
            Library { .. } | CreateFolder { .. } | RenameFolder { .. } | DeleteFolder { .. } => {
                if let Some(recording) = self.recording_status() {
                    let title = self.store.meeting(&recording.meeting_id)?.title;
                    self.rename_recording(&title);
                }
                self.emit(Event::MeetingsChanged);
                self.emit(Event::JobsChanged);
            }
            Summary { .. } => self.emit(Event::SummariesChanged),
            // A summary may be outdated by them.
            Speaker { .. } | MergeSpeakers { .. } | Passage { .. } => {
                self.emit(Event::MeetingsChanged);
                self.emit(Event::SummariesChanged);
            }
            TranscribeAgain { .. } => self.emit(Event::MeetingsChanged),
            Summarise { .. } | Notes { .. } | DeleteMeeting { .. } | Open { .. } => {}
        }
        self.emit(Event::AssistantChanged(conversation.into()));
        Ok(())
    }
}
