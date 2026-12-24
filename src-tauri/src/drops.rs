//! Audio files dropped onto the window. Everything here comes from macOS
//! itself, never from the page, so a dropped file counts as chosen by a person.

use crate::state::App;
use md_types::{AppError, ErrorCode};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager};

/// What can be imported, also offered by the open panel.
pub const AUDIO_EXTENSIONS: &[&str] = &["wav", "mp3", "m4a", "mp4", "aac", "flac"];
/// More at once is a mistake, such as a whole music library.
const MAX_FILES: usize = 500;

pub fn handle(app: &AppHandle, event: &DragDropEvent) {
    match event {
        DragDropEvent::Enter { paths, .. } => over(app, !paths.is_empty()),
        DragDropEvent::Leave => over(app, false),
        DragDropEvent::Drop { paths, .. } => {
            over(app, false);
            let (app, paths) = (app.clone(), paths.clone());
            // A folder may be on a slow drive.
            tauri::async_runtime::spawn_blocking(move || accept(&app, &paths));
        }
        _ => {}
    }
}

fn over(app: &AppHandle, files: bool) {
    let _ = app.emit("audio-drag", files);
}

fn accept(app: &AppHandle, paths: &[PathBuf]) {
    if paths.is_empty() {
        return;
    }
    let notice = |e: AppError| app.emit("notice", e);
    let mut files = audio_files(paths);
    if files.is_empty() {
        let _ = notice(
            AppError::new(
                ErrorCode::InvalidInput,
                "There is no audio Meeting Desk can use in what you dropped.",
            )
            .with_action("Drop WAV, MP3, M4A, MP4, AAC or FLAC files, or a folder with them."),
        );
        return;
    }
    if files.len() > MAX_FILES {
        files.truncate(MAX_FILES);
        let _ = notice(AppError::new(
            ErrorCode::InvalidInput,
            "Only the first 500 files were taken. Drop the others afterwards.",
        ));
    }
    let names = app.state::<App>().picked().add(files);
    let _ = app.emit("audio-dropped", names);
}

/// The supported files among these paths and directly inside these folders,
/// each once.
fn audio_files(paths: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = vec![];
    for path in paths {
        let mut inside = if path.is_dir() {
            std::fs::read_dir(path)
                .map(|entries| entries.flatten().map(|e| e.path()).collect())
                .unwrap_or_default()
        } else {
            vec![path.clone()]
        };
        inside.sort();
        for file in inside {
            if is_audio(&file) && !found.contains(&file) {
                found.push(file);
            }
        }
    }
    found
}

fn is_audio(path: &Path) -> bool {
    // Other systems leave hidden companions such as "._call.mp3".
    let hidden = path
        .file_name()
        .is_none_or(|n| n.as_encoded_bytes().starts_with(b"."));
    let supported = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| AUDIO_EXTENSIONS.iter().any(|a| a.eq_ignore_ascii_case(e)));
    !hidden && supported && path.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Picked;

    fn folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "b.MP3",
            "a.wav",
            "notes.txt",
            "._a.wav",
            "deep/c.m4a",
            "x.mp3/y.flac",
        ] {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        dir
    }

    fn names(files: &[PathBuf]) -> Vec<&str> {
        files
            .iter()
            .filter_map(|f| f.file_name()?.to_str())
            .collect()
    }

    #[test]
    fn a_folder_gives_the_audio_directly_in_it() {
        let dir = folder();
        assert_eq!(
            names(&audio_files(&[dir.path().into()])),
            ["a.wav", "b.MP3"]
        );
    }

    #[test]
    fn only_existing_audio_is_taken_and_only_once() {
        let dir = folder();
        let at = |name: &str| dir.path().join(name);
        let dropped = [
            at("b.MP3"),
            at("notes.txt"),
            at("missing.wav"),
            at("deep/c.m4a"),
            at("b.MP3"),
            dir.path().into(),
        ];
        let files = audio_files(&dropped);
        assert_eq!(names(&files), ["b.MP3", "c.m4a", "a.wav"]);
        assert!(audio_files(&[at("notes.txt")]).is_empty());
    }

    #[test]
    fn only_chosen_files_can_be_imported() {
        let dir = folder();
        let mut picked = Picked::default();
        let names = picked.add(audio_files(&[dir.path().into()]));
        assert_eq!(names.len(), 2);
        assert!(names.iter().all(|n| picked.allows(Path::new(n))));
        assert!(!picked.allows(&dir.path().join("deep/c.m4a")));
        assert!(!picked.allows(&dir.path().join("notes.txt")));
    }
}
