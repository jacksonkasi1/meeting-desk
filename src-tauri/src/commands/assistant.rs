use super::blocking;
use crate::state::App;
use md_engine::Engine;
use md_types::*;
use tauri::{AppHandle, Manager};

async fn with<T: Send + 'static>(
    app: AppHandle,
    f: impl FnOnce(&Engine) -> Result<T> + Send + 'static,
) -> Result<T> {
    blocking(move || f(&app.state::<App>().engine)).await
}

#[tauri::command]
pub async fn list_conversations(app: AppHandle) -> Result<Vec<ConversationInfo>> {
    with(app, |e| e.conversations()).await
}

#[tauri::command]
pub async fn get_conversation(app: AppHandle, id: String) -> Result<Conversation> {
    with(app, move |e| e.conversation(&id)).await
}

/// Returns at once. The answer follows in events.
#[tauri::command]
pub async fn ask_assistant(app: AppHandle, ask: AssistantAsk) -> Result<Conversation> {
    with(app, move |e| e.ask_assistant(&ask)).await
}

#[tauri::command]
pub async fn retry_assistant(app: AppHandle, message_id: String) -> Result<Conversation> {
    with(app, move |e| e.retry_assistant(&message_id)).await
}

#[tauri::command]
pub async fn stop_assistant(app: AppHandle, conversation_id: String) -> Result<()> {
    with(app, move |e| e.stop_assistant(&conversation_id)).await
}

#[tauri::command]
pub async fn rename_conversation(app: AppHandle, id: String, title: String) -> Result<()> {
    with(app, move |e| e.rename_conversation(&id, &title)).await
}

#[tauri::command]
pub async fn delete_conversation(app: AppHandle, id: String) -> Result<()> {
    with(app, move |e| e.delete_conversation(&id)).await
}

/// Only for a person's click on Apply.
#[tauri::command]
pub async fn apply_assistant_change(
    app: AppHandle,
    message_id: String,
    change_id: String,
    skip: Vec<u32>,
) -> Result<AssistantChange> {
    with(app, move |e| {
        e.apply_assistant_change(&message_id, &change_id, &skip)
    })
    .await
}

#[tauri::command]
pub async fn undo_assistant_change(
    app: AppHandle,
    message_id: String,
    change_id: String,
) -> Result<AssistantChange> {
    with(app, move |e| {
        e.undo_assistant_change(&message_id, &change_id)
    })
    .await
}

#[tauri::command]
pub async fn reject_assistant_change(
    app: AppHandle,
    message_id: String,
    change_id: String,
) -> Result<AssistantChange> {
    with(app, move |e| {
        e.reject_assistant_change(&message_id, &change_id)
    })
    .await
}

/// For a change that the window made itself.
#[tauri::command]
pub async fn settle_assistant_change(
    app: AppHandle,
    message_id: String,
    change_id: String,
    state: ChangeState,
    notes: Option<NotesUndo>,
) -> Result<AssistantChange> {
    with(app, move |e| {
        e.settle_assistant_change(&message_id, &change_id, state, notes.as_ref())
    })
    .await
}

#[tauri::command]
pub async fn notes_change_undo(
    app: AppHandle,
    message_id: String,
    change_id: String,
) -> Result<NotesUndo> {
    with(app, move |e| e.notes_change_undo(&message_id, &change_id)).await
}
