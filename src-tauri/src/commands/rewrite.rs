//! The card with a new version of a selected text. See docs/writing.md.

use super::blocking;
use crate::float::card::{self, Answer};
use md_types::*;
use tauri::AppHandle;

#[tauri::command]
pub async fn rewrite_card(app: AppHandle) -> Result<RewriteCard> {
    blocking(move || Ok(card::card(&app))).await
}

/// Takes no text from the page: Rust has the selection.
#[tauri::command]
pub async fn rewrite_run(app: AppHandle, id: u32, request: RewriteRequest) -> Result<RewriteText> {
    blocking(move || card::run(&app, id, &request)).await
}

#[tauri::command]
pub async fn rewrite_reset(app: AppHandle, id: u32) -> Result<RewriteText> {
    blocking(move || card::reset(&app, id)).await
}

/// What to do with the mistake at `issue`: take a suggestion, know the word
/// from now on, or leave it alone on this card.
#[tauri::command]
pub async fn rewrite_answer(
    app: AppHandle,
    id: u32,
    issue: usize,
    answer: Answer,
) -> Result<RewriteText> {
    blocking(move || card::answer(&app, id, issue, answer)).await
}

#[tauri::command]
pub async fn rewrite_insert(app: AppHandle, id: u32) -> Result<RewriteInserted> {
    blocking(move || card::insert(&app, id)).await
}

#[tauri::command]
pub async fn rewrite_copy(app: AppHandle, id: u32) -> Result<()> {
    blocking(move || card::copy(&app, id)).await
}

#[tauri::command]
pub async fn rewrite_close(app: AppHandle) -> Result<()> {
    blocking(move || {
        card::close(&app);
        Ok(())
    })
    .await
}

/// From the settings, to try it with whatever is selected now.
#[tauri::command]
pub fn open_rewrite(app: AppHandle) {
    card::open(&app);
}

/// Whether the connected online model may write new versions of a selected
/// text. Only a person turns this on.
#[tauri::command]
pub async fn set_online_rewrites(app: AppHandle, on: bool) -> Result<Settings> {
    blocking(move || super::online::change(&app, |online| online.rewrites = on)).await
}
