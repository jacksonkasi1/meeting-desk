//! The history of dictations, the apps a style is chosen for, and words that
//! are worth keeping.

use super::blocking;
use crate::float::apps;
use crate::state::App;
use md_types::*;
use tauri::{AppHandle, Manager};

#[tauri::command]
pub async fn list_dictations(app: AppHandle, query: Option<String>) -> Result<Vec<Dictation>> {
    blocking(move || app.state::<App>().engine.store.dictations(query.as_deref())).await
}

#[tauri::command]
pub async fn delete_dictation(app: AppHandle, id: i64) -> Result<()> {
    blocking(move || app.state::<App>().engine.store.delete_dictation(id)).await
}

#[tauri::command]
pub async fn clear_dictations(app: AppHandle) -> Result<()> {
    blocking(move || app.state::<App>().engine.store.clear_dictations()).await
}

/// How long the steps of the last dictations took, the newest first.
#[tauri::command]
pub fn dictation_times(app: tauri::State<App>) -> Vec<DictationTimes> {
    app.float.times()
}

/// For a style of their own.
#[tauri::command]
pub async fn running_apps(app: AppHandle) -> Result<Vec<RunningApp>> {
    blocking(move || Ok(apps::running(&app))).await
}

/// What a person made of words just dictated into one of our own texts. True if
/// a word of it is offered.
#[tauri::command]
pub async fn dictation_corrected(app: AppHandle, before: String, after: String) -> Result<bool> {
    blocking(move || Ok(app.state::<App>().float.corrected(&app, &before, &after))).await
}

/// The word a person corrected in one of our own texts, if it is one to learn.
#[tauri::command]
pub async fn corrected_word(
    app: AppHandle,
    before: String,
    after: String,
) -> Result<Option<DictionaryWord>> {
    blocking(move || {
        let settings = app.state::<App>().engine.store.settings()?;
        let word = || md_engine::corrected_word(&before, &after, &settings.dictionary);
        Ok(settings.learn_words.then(word).flatten())
    })
    .await
}
