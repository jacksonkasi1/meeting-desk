use super::blocking;
use crate::{links::WebLink, platform, state::App};
use base64::{prelude::BASE64_STANDARD, Engine as _};
use md_store::MAX_PICTURE_BYTES;
use md_types::*;
use tauri::{AppHandle, Emitter, Manager};

#[tauri::command]
pub async fn get_notes(app: AppHandle, meeting_id: String) -> Result<MeetingNotes> {
    blocking(move || app.state::<App>().engine.store.notes(&meeting_id)).await
}

#[tauri::command]
pub async fn save_notes(app: AppHandle, meeting_id: String, blocks: Vec<NoteBlock>) -> Result<()> {
    blocking(move || {
        let store = &app.state::<App>().engine.store;
        store.save_notes(&meeting_id, &blocks)?;
        let _ = app.emit("notes-changed", ());
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn add_note_picture(
    app: AppHandle,
    meeting_id: String,
    data: String,
) -> Result<NoteBlock> {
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
        let picture = store.note_picture(&meeting_id, &id)?;
        let mut url = format!("data:{};base64,", picture.media_type);
        BASE64_STANDARD.encode_string(&picture.data, &mut url);
        Ok(url)
    })
    .await
}

/// Only for a person's click on a link. The app itself requests nothing.
#[tauri::command]
pub async fn open_link(url: String) -> Result<()> {
    blocking(move || platform::open_in_browser(&WebLink::parse(&url)?)).await
}

fn decode(data: &str) -> Result<Vec<u8>> {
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
}
