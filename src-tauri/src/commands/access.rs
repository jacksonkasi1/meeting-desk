//! Which window may call what. Tauri itself lets every window call every
//! command of the app.

use crate::float::windows::{NOTETAKER, QUICK_NOTES, REWRITE};

const CONTROL: &[&str] = &[
    "float_ready",
    "float_settled",
    "float_height",
    "float_press",
    "float_menu",
    "float_drag",
    "float_learn",
    "dictation_cancel",
    "dictation_keep",
    "dictation_dismiss",
    "dictation_copy",
    "dictation_paste",
    "dictation_help",
    "answer_call_notice",
];

/// For both small windows.
const SMALL: &[&str] = &[
    "get_settings",
    "system_info",
    "list_models",
    "open_link",
    "open_main",
    "close_window",
    "claim_notes",
    "release_notes",
    "dictate_here",
    "dictation_field",
    "dictation_cancel",
    "dictation_escape",
    "dictation_dismiss",
    "dictation_help",
    "pick_note_files",
    "list_meetings",
    "list_conversations",
    "get_conversation",
    "ask_assistant",
    "retry_assistant",
    "stop_assistant",
    "apply_assistant_change",
    "undo_assistant_change",
    "reject_assistant_change",
    "settle_assistant_change",
    "notes_change_undo",
];

const MEETING: &[&str] = &[
    "start_recording",
    "record_more",
    "set_recording_language",
    "set_recording_sources",
    "pause_recording",
    "resume_recording",
    "set_recording_muted",
    "stop_recording",
    "recording_status",
    "live_transcript",
    "list_input_devices",
    "mic_permission",
    "request_mic_permission",
    "open_mic_settings",
    "computer_sound_permission",
    "request_computer_sound_permission",
    "open_computer_sound_settings",
    "get_notes_document",
    "save_notes_document",
    "add_note_file",
    "save_note_file",
    "add_note_picture",
    "note_picture",
    "get_summary",
    "get_summary_document",
    "get_transcript",
    "list_folders",
    "list_jobs",
    "keep_notetaker_on_top",
];

const NOTES: &[&str] = &[
    "quick_notes",
    "quick_note",
    "new_quick_note",
    "save_quick_note",
    "delete_quick_note",
    "restore_quick_note",
    "attach_quick_note",
    "quick_note_versions",
    "quick_note_version",
    "restore_quick_note_version",
    "quick_desk",
    "save_quick_desk",
    "add_quick_note_file",
    "add_quick_note_picture",
    "quick_note_picture",
    "save_quick_note_file",
    "wanted_quick_note",
    "resize_quick_notes",
    "recording_status",
];

/// The card of a selected text. It can do nothing else.
const CARD: &[&str] = &[
    "rewrite_card",
    "rewrite_run",
    "rewrite_reset",
    "rewrite_answer",
    "rewrite_insert",
    "rewrite_copy",
    "rewrite_close",
    "dictation_help",
    "open_main",
];

pub fn may_call(window: &str, command: &str) -> bool {
    let among = |lists: &[&[&str]]| lists.iter().any(|list| list.contains(&command));
    match window {
        // Only the control knows its own size and buttons, and only the card
        // has the selected text.
        "main" => !command.starts_with("float_") && !command.starts_with("rewrite_"),
        "float" => among(&[CONTROL]),
        NOTETAKER => among(&[SMALL, MEETING]),
        QUICK_NOTES => among(&[SMALL, NOTES]),
        REWRITE => among(&[CARD]),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_may_only_do_its_own_work() {
        assert!(may_call("float", "float_press"));
        assert!(may_call("main", "delete_trashed"));
        assert!(may_call(NOTETAKER, "stop_recording"));
        assert!(may_call(QUICK_NOTES, "save_quick_note"));
        assert!(may_call(REWRITE, "rewrite_insert"));
        assert!(may_call("main", "open_rewrite"));
        for (window, command) in [
            ("float", "get_transcript"),
            ("float", "update_settings"),
            ("main", "float_height"),
            (NOTETAKER, "trash_meeting"),
            (QUICK_NOTES, "delete_trashed"),
            (QUICK_NOTES, "get_transcript"),
            (QUICK_NOTES, "remove_model"),
            (NOTETAKER, "clean_storage"),
            // The Calendar of the Mac is shown beside the meetings only.
            (NOTETAKER, "calendar_events"),
            (QUICK_NOTES, "request_calendar_permission"),
            (QUICK_NOTES, "keep_notetaker_on_top"),
            ("float", "keep_notetaker_on_top"),
            // Listening again, and erasing the audio, belong to the main window.
            (NOTETAKER, "play_meeting"),
            (NOTETAKER, "delete_meeting_audio"),
            (QUICK_NOTES, "play_segment"),
            ("float", "pause_playback"),
            ("other", "get_settings"),
            // The card reads and changes one selected text, and nothing else.
            (REWRITE, "get_settings"),
            (REWRITE, "update_settings"),
            (REWRITE, "get_transcript"),
            ("main", "rewrite_insert"),
            (QUICK_NOTES, "rewrite_card"),
            ("float", "rewrite_run"),
        ] {
            assert!(!may_call(window, command), "{window} {command}");
        }
    }

    /// A misspelled name would be refused without anyone noticing.
    #[test]
    fn every_name_is_a_command() {
        let all = include_str!("mod.rs");
        for name in [CONTROL, SMALL, MEETING, NOTES, CARD].concat() {
            assert!(all.contains(&format!("::{name},")), "{name}");
        }
    }
}
