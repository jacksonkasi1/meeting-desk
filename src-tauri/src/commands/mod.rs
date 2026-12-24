//! The complete surface the window can call. Commands that touch disks,
//! devices or models are async so they never block the interface.

mod folders;
mod meetings;
mod models;
mod notes;
mod recording;
mod settings;
mod summaries;
mod transcript;

use md_types::{AppError, Result};
use tauri::ipc::Invoke;

pub fn handler() -> impl Fn(Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        folders::list_folders,
        folders::create_folder,
        folders::rename_folder,
        folders::delete_folder,
        folders::set_meeting_folder,
        meetings::list_meetings,
        meetings::meeting_overview,
        meetings::reveal_meeting_audio,
        meetings::rename_meeting,
        meetings::delete_meeting,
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
        recording::set_recording_language,
        recording::set_recording_sources,
        recording::pause_recording,
        recording::resume_recording,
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
        transcript::play_segment,
        transcript::stop_playback,
        summaries::get_summary,
        summaries::summarize_meeting,
        summaries::cancel_summary,
        summaries::summary_backlog,
        summaries::summarize_all,
        summaries::cancel_summarize_all,
        summaries::plan_library,
        summaries::cancel_library_plan,
        summaries::apply_library_plan,
        notes::get_notes,
        notes::save_notes,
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
    ]
}

/// Runs blocking work off the interface thread.
async fn blocking<T: Send + 'static>(f: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(f)
        .await
        .unwrap_or_else(|_| Err(AppError::internal("Something went wrong. Try again.")))
}
