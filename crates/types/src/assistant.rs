//! Talking to the Assistant about meetings, and the changes it proposes.
//! See docs/assistant.md.

use crate::{ActionItem, AppError, LibraryPlan, UsedModel};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The meetings a question may reach.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum AssistantScope {
    All,
    Folder { id: String },
    Meetings { ids: Vec<String> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MeetingPart {
    Summary,
    Transcript,
    Notes,
}

/// What a person selected before asking.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantSelection {
    pub text: String,
    /// The passages it is in. Empty outside a transcript.
    pub segment_ids: Vec<String>,
}

/// What a person is looking at, so that "this" has a meaning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantFocus {
    pub meeting_id: String,
    pub part: MeetingPart,
    pub selection: Option<AssistantSelection>,
    /// The block of the notes the cursor is in; see [`NotesSpot`].
    pub notes_block: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantAsk {
    /// Null starts a new conversation.
    pub conversation_id: Option<String>,
    pub text: String,
    pub scope: AssistantScope,
    pub focus: Option<AssistantFocus>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConversationInfo {
    pub id: String,
    /// The first question, shortened, unless a person renamed it.
    pub title: String,
    pub scope: AssistantScope,
    #[ts(type = "number")]
    pub updated_at_ms: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Conversation {
    pub info: ConversationInfo,
    pub messages: Vec<AssistantMessage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MessageRole {
    Person,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum MessageState {
    Done,
    /// Something else needs the model or the memory first.
    Waiting,
    /// Finding and reading what the question is about.
    Reading,
    Writing,
    /// By a person, or because the application quit. What was written stays.
    Stopped,
    Failed {
        error: AppError,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantMessage {
    pub id: String,
    pub role: MessageRole,
    #[ts(type = "number")]
    pub at_ms: i64,
    /// Simple Markdown: paragraphs, `#` headings, lists, `**bold**`,
    /// `*italic*`. "[2]" refers to the source with that number.
    pub text: String,
    pub state: MessageState,
    pub sources: Vec<AssistantSource>,
    pub changes: Vec<AssistantChange>,
    /// Of a person's message: what was selected, to show above it.
    pub selection: Option<AssistantSelection>,
    pub model: Option<UsedModel>,
}

/// Where something in an answer comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantSource {
    pub number: u32,
    pub meeting_id: String,
    pub meeting_title: String,
    pub part: MeetingPart,
    /// In a transcript: the passage, when it was said and by whom.
    pub segment_id: Option<String>,
    #[ts(type = "number | null")]
    pub start_ms: Option<i64>,
    pub speaker: Option<String>,
    /// A few words of it.
    pub excerpt: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ChangeState {
    /// Nothing happened yet. A person decides.
    Proposed,
    Applied,
    Rejected,
    Undone,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantChange {
    pub id: String,
    pub state: ChangeState,
    /// Whether "Undo" can bring back what was there.
    pub can_undo: bool,
    pub what: ProposedChange,
}

/// The part of a summary a person reads and the Assistant may rewrite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SummaryContent {
    pub overview: String,
    pub key_points: Vec<String>,
    pub decisions: Vec<String>,
    pub actions: Vec<ActionItem>,
}

/// A block is a paragraph, a heading or the paragraph of a list item, counted
/// from 0 in reading order through the whole document. Pictures and files are
/// not counted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum NotesSpot {
    /// Where the cursor was when the question was asked.
    Cursor,
    /// Instead of what was selected when the question was asked.
    Selection,
    End,
    /// `text` is what the block says now, in case it moves meanwhile.
    After {
        block: u32,
        text: String,
    },
    Replace {
        block: u32,
        text: String,
    },
}

/// Something the Assistant proposes to do. Nothing happens until a person
/// agrees, except that nothing is changed by `Open`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum ProposedChange {
    /// New titles and folders for one or many meetings.
    Library {
        plan: LibraryPlan,
    },
    CreateFolder {
        name: String,
    },
    #[serde(rename_all = "camelCase")]
    RenameFolder {
        folder_id: String,
        current_name: String,
        new_name: String,
    },
    /// The meetings in it stay.
    #[serde(rename_all = "camelCase")]
    DeleteFolder {
        folder_id: String,
        name: String,
    },
    #[serde(rename_all = "camelCase")]
    Summary {
        meeting_id: String,
        meeting_title: String,
        before: SummaryContent,
        after: SummaryContent,
    },
    /// Done by the window: only the editor knows the cursor.
    #[serde(rename_all = "camelCase")]
    Notes {
        meeting_id: String,
        meeting_title: String,
        spot: NotesSpot,
        /// What is replaced, empty when something is only added.
        before: String,
        /// Simple Markdown. Empty removes what is replaced.
        markdown: String,
    },
    #[serde(rename_all = "camelCase")]
    Speaker {
        meeting_id: String,
        meeting_title: String,
        speaker_id: String,
        current_name: String,
        new_name: String,
    },
    #[serde(rename_all = "camelCase")]
    MergeSpeakers {
        meeting_id: String,
        meeting_title: String,
        from_id: String,
        from_name: String,
        into_id: String,
        into_name: String,
    },
    /// New words for one passage of a transcript.
    #[serde(rename_all = "camelCase")]
    Passage {
        meeting_id: String,
        meeting_title: String,
        segment_id: String,
        #[ts(type = "number")]
        start_ms: i64,
        before: String,
        after: String,
    },
    /// Writes new summaries, after this answer.
    #[serde(rename_all = "camelCase")]
    Summarise {
        meetings: Vec<MeetingRef>,
    },
    #[serde(rename_all = "camelCase")]
    TranscribeAgain {
        meeting: MeetingRef,
    },
    /// Done by the window, which asks once more. Cannot be undone.
    #[serde(rename_all = "camelCase")]
    DeleteMeeting {
        meeting: MeetingRef,
    },
    /// Goes there when a person clicks it.
    Open {
        place: AppPlace,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MeetingRef {
    pub meeting_id: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", tag = "kind")]
#[ts(export)]
pub enum AppPlace {
    #[serde(rename_all = "camelCase")]
    Meeting {
        meeting: MeetingRef,
        part: Option<MeetingPart>,
        segment_id: Option<String>,
    },
    Folder {
        id: String,
        name: String,
    },
    Meetings,
    /// Starts recording once a person clicks it.
    Recording,
    Import,
    Models,
    Settings,
}

/// The notes around a change that the window made, for undoing it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotesUndo {
    #[ts(type = "unknown")]
    pub before: serde_json::Value,
    #[ts(type = "unknown")]
    pub after: serde_json::Value,
}

/// An answer while it is written: all of its text so far.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AssistantWriting {
    pub conversation_id: String,
    pub message_id: String,
    pub text: String,
}
