//! Questions about calls in other apps. See docs/calls.md.

use crate::calls::Calls;
use md_types::CallNotice;
use tauri::State;

#[tauri::command]
pub fn call_notice(calls: State<Calls>) -> Option<CallNotice> {
    calls.notice()
}

/// Ignored if the question has gone meanwhile.
#[tauri::command]
pub fn answer_call_notice(calls: State<Calls>, id: u32, yes: bool) {
    calls.answer(id, yes);
}
