//! The complete surface the window can call. Commands that touch disks,
//! devices or models are async so they never block the interface.

mod access;
mod ai_apps;
mod assistant;
mod calendar;
mod calls;
mod dictation;
mod floating;
mod folders;
mod meetings;
mod models;
mod notes;
mod online;
mod playback;
mod quick_notes;
mod recording;
mod rewrite;
mod settings;
mod storage;
mod summaries;
mod transcript;
mod trash;
mod voice;
mod window;

pub use meetings::rename as rename_meeting;

use md_types::{AppError, Result};
use tauri::ipc::Invoke;

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    let all: fn(Invoke) -> bool = tauri::generate_handler![
        assistant::list_conversations,
        assistant::get_conversation,
        assistant::ask_assistant,
        assistant::retry_assistant,
        assistant::stop_assistant,
        assistant::rename_conversation,
        assistant::delete_conversation,
        assistant::apply_assistant_change,
        assistant::undo_assistant_change,
        assistant::reject_assistant_change,
        assistant::settle_assistant_change,
        assistant::notes_change_undo,
        calls::call_notice,
        calls::answer_call_notice,
        folders::list_folders,
        folders::create_folder,
        folders::rename_folder,
        folders::set_folder_look,
        folders::delete_folder,
        folders::set_meeting_folder,
        meetings::list_meetings,
        meetings::meeting_overview,
        meetings::reveal_meeting_audio,
        meetings::rename_meeting,
        meetings::trash_meeting,
        meetings::take_back_import,
        trash::list_trash,
        trash::restore_meeting,
        trash::delete_trashed,
        meetings::finish_review,
        meetings::pick_audio_files,
        meetings::import_audio,
        meetings::list_jobs,
        meetings::cancel_job,
        meetings::retry_job,
        meetings::transcribe_again,
        recording::list_input_devices,
        recording::mic_permission,
        recording::request_mic_permission,
        recording::open_mic_settings,
        recording::computer_sound_permission,
        recording::request_computer_sound_permission,
        recording::open_computer_sound_settings,
        recording::start_mic_test,
        recording::mic_test_levels,
        recording::stop_mic_test,
        recording::start_recording,
        recording::record_more,
        recording::set_recording_language,
        recording::set_recording_sources,
        recording::pause_recording,
        recording::resume_recording,
        recording::set_recording_muted,
        recording::stop_recording,
        recording::recording_status,
        recording::live_transcript,
        transcript::get_transcript,
        transcript::edit_segment,
        transcript::reassign_segment,
        transcript::reassign_to_new_speaker,
        transcript::set_segment_flag,
        transcript::rename_speaker,
        transcript::merge_speakers,
        transcript::undo_edit,
        transcript::list_transcript_versions,
        transcript::get_transcript_version,
        transcript::restore_transcript_version,
        playback::play_meeting,
        playback::play_segment,
        playback::pause_playback,
        playback::set_playback_speed,
        playback::playback_state,
        playback::stop_playback,
        playback::delete_meeting_audio,
        summaries::get_summary,
        summaries::summarize_meeting,
        summaries::cancel_summary,
        summaries::summary_backlog,
        summaries::summarize_all,
        summaries::cancel_summarize_all,
        summaries::get_summary_document,
        summaries::save_summary_document,
        summaries::summary_version,
        summaries::restore_summary_version,
        summaries::preview_summary,
        notes::get_notes_document,
        notes::save_notes_document,
        notes::add_note_file,
        notes::pick_note_files,
        notes::save_note_file,
        notes::add_note_picture,
        notes::note_picture,
        notes::open_link,
        models::list_models,
        models::download_model,
        models::cancel_download,
        models::import_model,
        models::local_models,
        models::use_local_model,
        models::verify_model,
        models::reveal_model,
        models::activate_model,
        models::unload_model,
        models::remove_model,
        settings::get_settings,
        settings::update_settings,
        settings::system_info,
        settings::early_notices,
        settings::choose_storage_folder,
        storage::storage_report,
        storage::clean_storage,
        ai_apps::ai_apps_info,
        ai_apps::set_ai_apps_access,
        online::online_apps,
        online::online_app_icons,
        online::connect_online_app,
        online::disconnect_online_app,
        online::choose_online_model,
        online::set_online_summaries,
        online::set_online_pictures,
        online::open_online_app,
        voice::voice_services,
        voice::choose_voice_service,
        voice::save_voice_key,
        voice::remove_voice_key,
        quick_notes::quick_notes,
        quick_notes::quick_notes_of,
        quick_notes::quick_note,
        quick_notes::new_quick_note,
        quick_notes::save_quick_note,
        quick_notes::delete_quick_note,
        quick_notes::restore_quick_note,
        quick_notes::attach_quick_note,
        quick_notes::quick_note_versions,
        quick_notes::quick_note_version,
        quick_notes::restore_quick_note_version,
        quick_notes::quick_desk,
        quick_notes::save_quick_desk,
        quick_notes::add_quick_note_file,
        quick_notes::add_quick_note_picture,
        quick_notes::quick_note_picture,
        quick_notes::save_quick_note_file,
        floating::float_ready,
        floating::float_settled,
        floating::float_height,
        floating::float_press,
        floating::float_menu,
        floating::float_drag,
        floating::float_learn,
        dictation::list_dictations,
        dictation::dictation_times,
        dictation::delete_dictation,
        dictation::clear_dictations,
        dictation::running_apps,
        dictation::corrected_word,
        dictation::dictation_corrected,
        floating::dictate_here,
        floating::dictation_field,
        floating::dictation_cancel,
        floating::dictation_escape,
        floating::dictation_keep,
        floating::dictation_dismiss,
        floating::dictation_copy,
        floating::dictation_paste,
        floating::dictation_help,
        floating::shortcuts,
        floating::set_shortcut,
        floating::pause_shortcuts,
        floating::accessibility,
        floating::request_accessibility,
        floating::open_main,
        floating::open_notetaker,
        floating::keep_notetaker_on_top,
        floating::open_quick_notes,
        floating::wanted_quick_note,
        floating::resize_quick_notes,
        floating::close_window,
        floating::claim_notes,
        floating::release_notes,
        window::window_full_screen,
        calendar::calendar_permission,
        calendar::request_calendar_permission,
        calendar::open_calendar_settings,
        calendar::calendar_events,
        rewrite::rewrite_card,
        rewrite::rewrite_run,
        rewrite::rewrite_reset,
        rewrite::rewrite_answer,
        rewrite::rewrite_insert,
        rewrite::rewrite_copy,
        rewrite::rewrite_close,
        rewrite::open_rewrite,
        rewrite::set_online_rewrites,
    ];
    move |invoke| {
        let label = invoke.message.webview_ref().label();
        if access::may_call(label, invoke.message.command()) {
            return all(invoke);
        }
        invoke
            .resolver
            .reject(AppError::internal("This window may not do that."));
        true
    }
}

/// Runs blocking work off the interface thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .unwrap_or_else(|_| Err(AppError::internal("Something went wrong. Try again.")))
}
