use super::blocking;
use crate::{drops, links::WebLink, platform, state::App};
use base64::{prelude::BASE64_STANDARD, Engine as _};
use md_store::{NotePicture, SavedNoteFile, MAX_NOTE_FILE_BYTES, MAX_PICTURE_BYTES};
use md_types::*;
use serde_json::Value;
use std::fs::File;
use std::io::Read;
use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
pub async fn get_notes_document(app: AppHandle, meeting_id: String) -> Result<NotesDocument> {
    blocking(move || app.state::<App>().engine.store.notes_document(&meeting_id)).await
}

/// The store refuses anything that is not listed in docs/notes.md.
#[tauri::command]
pub async fn save_notes_document(app: AppHandle, meeting_id: String, doc: Value) -> Result<()> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        store.save_notes_document(&meeting_id, &doc)?;
        let _ = app.emit("notes-changed", ());
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn pick_note_files(app: AppHandle) -> Result<Vec<String>> {
    blocking(move || {
        let kinds = [drops::PICTURE_EXTENSIONS, drops::DOCUMENT_EXTENSIONS].concat();
        let files = app
            .dialog()
            .file()
            .set_title("Add files")
            .add_filter("Pictures and documents", &kinds)
            .blocking_pick_files()
            .unwrap_or_default();
        let files = files.into_iter().filter_map(|f| f.into_path().ok());
        Ok(app.state::<App>().picked().add(files))
    })
    .await
}

/// Only for a file that a person dropped on the window or chose in a panel.
#[tauri::command]
pub async fn add_note_file(app: AppHandle, meeting_id: String, path: String) -> Result<NoteFile> {
    blocking(move || {
        let (name, data) = chosen_file(&app, Path::new(&path))?;
        let store = &app.state::<App>().engine.store;
        store.add_note_file(&meeting_id, &name, data)
    })
    .await
}

/// Asks where, and writes a readable copy there and nowhere else.
#[tauri::command]
pub async fn save_note_file(app: AppHandle, meeting_id: String, id: String) -> Result<()> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        let name = store.note_file_name(&meeting_id, &id)?;
        save_copy(&app, &name, || store.note_file(&meeting_id, &id))
    })
    .await
}

#[tauri::command]
pub async fn add_note_picture(
    app: AppHandle,
    meeting_id: String,
    data: String,
) -> Result<NoteFile> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        store.add_note_picture(&meeting_id, &decode(&data)?)
    })
    .await
}

/// The picture as an address the page can show.
#[tauri::command]
pub async fn note_picture(app: AppHandle, meeting_id: String, id: String) -> Result<String> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        Ok(address(&store.note_picture(&meeting_id, &id)?))
    })
    .await
}

/// Only for a person's click on a link. The app itself requests nothing.
#[tauri::command]
pub async fn open_link(url: String) -> Result<()> {
    blocking(move || platform::open_in_browser(&WebLink::in_notes(&url)?)).await
}

/// Name and content of a file that a person dropped or chose, and of no other.
pub(super) fn chosen_file(app: &AppHandle, path: &Path) -> Result<(String, Vec<u8>)> {
    // The end-to-end test cannot use the system's open panel.
    if !cfg!(feature = "dev-harness") && !app.state::<App>().picked().allows(path) {
        return Err(refused("Choose the file with Add Files."));
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    Ok((name.into_owned(), read(path)?))
}

/// Asks where, and only then reads the file and writes it there.
pub(super) fn save_copy(
    app: &AppHandle,
    name: &str,
    file: impl FnOnce() -> Result<SavedNoteFile>,
) -> Result<()> {
    let chosen = app
        .dialog()
        .file()
        .set_title("Save a copy")
        .set_file_name(name)
        .blocking_save_file();
    let Some(path) = chosen.and_then(|f| f.into_path().ok()) else {
        return Ok(());
    };
    std::fs::write(path, file()?.data).map_err(|_| {
        AppError::new(
            ErrorCode::StorageUnavailable,
            "The copy could not be saved there.",
        )
        .with_action("Choose another folder, or free some space.")
    })
}

/// A picture as an address the page can show.
pub(super) fn address(picture: &NotePicture) -> String {
    let mut url = format!("data:{};base64,", picture.media_type);
    BASE64_STANDARD.encode_string(&picture.data, &mut url);
    url
}

/// Never more than a file in the notes may have.
fn read(path: &Path) -> Result<Vec<u8>> {
    let unreadable = |_| {
        refused("This file could not be read.")
            .with_action("Check that it still exists and that you may open it.")
    };
    let file = File::open(path).map_err(unreadable)?;
    let size = file.metadata().map_err(unreadable)?;
    if !size.is_file() {
        return Err(refused("Only files can be added, not folders."));
    }
    let too_large = || refused("This file is too large. Use one of up to 25 MB.");
    let most = MAX_NOTE_FILE_BYTES as u64;
    if size.len() > most {
        return Err(too_large());
    }
    let mut data = Vec::with_capacity(size.len() as usize);
    // It may still grow.
    file.take(most + 1)
        .read_to_end(&mut data)
        .map_err(unreadable)?;
    if data.len() as u64 > most {
        return Err(too_large());
    }
    Ok(data)
}

pub(super) fn decode(data: &str) -> Result<Vec<u8>> {
    // Four characters stand for three bytes.
    if data.len() > MAX_PICTURE_BYTES.div_ceil(3) * 4 {
        return Err(refused(
            "This picture is too large. Use one of up to 10 MB.",
        ));
    }
    BASE64_STANDARD
        .decode(data)
        .map_err(|_| refused("The picture could not be read."))
}

fn refused(message: &str) -> AppError {
    AppError::new(ErrorCode::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pictures_from_the_page_are_decoded_within_the_limit() {
        assert_eq!(decode("aGk=").unwrap(), b"hi");
        for bad in ["data:image/png;base64,aGk=", "aGk", "a b c d ", "é"] {
            let error = decode(bad).unwrap_err();
            assert_eq!(error.message, "The picture could not be read.");
        }
        let largest = BASE64_STANDARD.encode(vec![0; MAX_PICTURE_BYTES]);
        assert_eq!(decode(&largest).unwrap().len(), MAX_PICTURE_BYTES);
        let error = decode(&format!("{largest}AAAA")).unwrap_err();
        assert!(error.message.contains("10 MB"));
    }

    #[test]
    fn only_files_within_the_limit_are_read() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.txt");
        std::fs::write(&path, b"words").unwrap();
        assert_eq!(read(&path).unwrap(), b"words");
        let large = File::create(&path).unwrap();
        large.set_len(MAX_NOTE_FILE_BYTES as u64 + 1).unwrap();
        assert!(read(&path).unwrap_err().message.contains("25 MB"));
        for bad in [dir.path().to_owned(), dir.path().join("secret.txt")] {
            let error = read(&bad).unwrap_err();
            assert_eq!(error.code, ErrorCode::InvalidInput);
            assert!(!format!("{error:?}").contains("secret"));
        }
    }
}
