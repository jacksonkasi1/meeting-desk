//! What a person drags over the window and drops on it. Everything here comes
//! from macOS itself, never from the page, so a dropped file counts as chosen
//! by a person.
//!
//! Tauri calls the positions physical, but on macOS they are points of the
//! window, which are the CSS pixels of the page on every screen.

use crate::state::App;
use crate::{links::WebLink, platform};
use md_types::{AppError, Dragged, Dropped, DroppedItem, DroppedKind, ErrorCode};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tauri::{AppHandle, DragDropEvent, Emitter, Manager, PhysicalPosition};

/// What can be imported, also offered by the open panel: sound, and videos
/// whose sound can be read.
pub const AUDIO_EXTENSIONS: &[&str] = &[
    "wav", "mp3", "m4a", "mp4", "m4v", "mov", "aac", "flac", "aiff", "aif",
];
pub const PICTURE_EXTENSIONS: &[&str] = &["png", "jpg", "jpeg", "gif", "webp"];
pub const DOCUMENT_EXTENSIONS: &[&str] =
    &["pdf", "docx", "pptx", "xlsx", "rtf", "txt", "md", "csv"];
/// More at once is a mistake, such as a whole music library.
const MAX_FILES: usize = 500;
/// The mouse moves more often than the page can draw.
const PAUSE: Duration = Duration::from_millis(33);

/// What is over the window now.
#[derive(Default)]
pub struct Drag {
    /// Tells one drag from the next.
    number: u64,
    /// None until the files were looked at.
    kinds: Option<Vec<DroppedKind>>,
    at: (f64, f64),
    sent: Option<Instant>,
}

impl Drag {
    fn start(&mut self, at: (f64, f64)) -> u64 {
        *self = Self {
            number: self.number + 1,
            at,
            ..Self::default()
        };
        self.number
    }

    /// The new place, unless the page was told of one just now.
    fn moved(&mut self, at: (f64, f64), now: Instant) -> Option<Dragged> {
        self.at = at;
        if self.sent.is_some_and(|sent| now - sent < PAUSE) {
            return None;
        }
        self.sent = Some(now);
        self.shown()
    }

    /// Nothing when the drag is over already.
    fn known(&mut self, number: u64, kinds: Vec<DroppedKind>) -> Option<Dragged> {
        if number != self.number {
            return None;
        }
        self.kinds = Some(kinds);
        self.shown()
    }

    fn shown(&self) -> Option<Dragged> {
        let kinds = self.kinds.clone().filter(|kinds| !kinds.is_empty())?;
        let (x, y) = self.at;
        Some(Dragged { kinds, x, y })
    }
}

pub fn handle(app: &AppHandle, window: &str, event: &DragDropEvent) {
    // A drag without files may hold a link from a browser.
    match event {
        DragDropEvent::Enter { paths, position } => {
            let link = paths.is_empty().then(link).flatten();
            entered(app, window, paths.clone(), link, *position);
        }
        DragDropEvent::Over { position } => {
            let state = app.state::<App>();
            let mut drag = state.drag();
            if let Some(dragged) = drag.moved((position.x, position.y), Instant::now()) {
                let _ = app.emit_to(window, "files-drag", dragged);
            }
        }
        DragDropEvent::Leave => left(app, window),
        DragDropEvent::Drop { paths, position } => {
            let link = paths.is_empty().then(link).flatten();
            dropped(app, window, paths.clone(), link, *position);
        }
        _ => {}
    }
}

fn entered(
    app: &AppHandle,
    window: &str,
    paths: Vec<PathBuf>,
    link: Option<DroppedItem>,
    at: PhysicalPosition<f64>,
) {
    let number = app.state::<App>().drag().start((at.x, at.y));
    let (app, window) = (app.clone(), window.to_owned());
    // A folder may be on a slow drive, and the window must keep moving.
    tauri::async_runtime::spawn_blocking(move || {
        let mut kinds: Vec<DroppedKind> = link.iter().map(|l| l.kind).collect();
        for path in paths.iter().take(MAX_FILES) {
            // What is in a folder is found out when it is dropped.
            let kind = if path.is_dir() {
                DroppedKind::Audio
            } else {
                kind_of(path)
            };
            if !kinds.contains(&kind) {
                kinds.push(kind);
            }
        }
        let state = app.state::<App>();
        // Sent while it is held, so that the end of the drag comes after it.
        let mut drag = state.drag();
        if let Some(dragged) = drag.known(number, kinds) {
            let _ = app.emit_to(&window, "files-drag", dragged);
        }
    });
}

fn left(app: &AppHandle, window: &str) {
    let state = app.state::<App>();
    let mut drag = state.drag();
    drag.start((0.0, 0.0));
    let _ = app.emit_to(window, "files-drag", None::<Dragged>);
}

/// Also used by the end-to-end tests, which cannot fill the pasteboard.
pub fn dropped(
    app: &AppHandle,
    window: &str,
    paths: Vec<PathBuf>,
    link: Option<DroppedItem>,
    at: PhysicalPosition<f64>,
) {
    left(app, window);
    let (app, window) = (app.clone(), window.to_owned());
    tauri::async_runtime::spawn_blocking(move || {
        let (mut items, files) = sort(&paths);
        items.extend(link);
        if items.is_empty() {
            return;
        }
        if items.len() > MAX_FILES {
            items.truncate(MAX_FILES);
            let _ = app.emit_to(
                &window,
                "notice",
                AppError::new(
                    ErrorCode::InvalidInput,
                    "Only the first 500 files were taken. Drop the others afterwards.",
                ),
            );
        }
        app.state::<App>()
            .picked()
            .add(files.into_iter().take(MAX_FILES));
        let (x, y) = (at.x, at.y);
        let _ = app.emit_to(&window, "files-dropped", Dropped { items, x, y });
    });
}

/// The link that is being dragged, if there is one the app can open.
fn link() -> Option<DroppedItem> {
    let (address, title) = platform::dragged_text()?;
    web_link(&address, title.as_deref())
}

pub fn web_link(address: &str, title: Option<&str>) -> Option<DroppedItem> {
    let path = WebLink::parse(address.trim()).ok()?.as_str().to_owned();
    let title: String = title
        .unwrap_or_default()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(300)
        .collect();
    Some(DroppedItem {
        kind: DroppedKind::Link,
        name: if title.is_empty() {
            address.trim().to_owned()
        } else {
            title
        },
        path,
    })
}

/// What was dropped, each thing once, and the files among it that can be
/// used. A folder stands for the audio directly in it.
fn sort(paths: &[PathBuf]) -> (Vec<DroppedItem>, Vec<PathBuf>) {
    let mut items: Vec<DroppedItem> = vec![];
    let mut files = vec![];
    let mut add = |path: &Path, kind: DroppedKind| {
        // The page could not ask for one whose name is not Unicode.
        let kind = path.to_str().map_or(DroppedKind::Unsupported, |_| kind);
        let item = DroppedItem {
            kind,
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
        };
        if items.iter().any(|i| i.path == item.path) {
            return;
        }
        items.push(item);
        if kind != DroppedKind::Unsupported {
            files.push(path.to_owned());
        }
    };
    for path in paths {
        if path.is_dir() {
            let audio = audio_in(path);
            if audio.is_empty() {
                add(path, DroppedKind::Unsupported);
            }
            audio.iter().for_each(|f| add(f, DroppedKind::Audio));
        } else {
            let kind = if path.is_file() {
                kind_of(path)
            } else {
                DroppedKind::Unsupported
            };
            add(path, kind);
        }
    }
    (items, files)
}

fn audio_in(folder: &Path) -> Vec<PathBuf> {
    let mut inside: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|entries| entries.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    inside.retain(|f| kind_of(f) == DroppedKind::Audio && f.is_file());
    inside.sort();
    inside
}

/// By its name alone.
fn kind_of(path: &Path) -> DroppedKind {
    // Other systems leave hidden companions such as "._call.mp3".
    let hidden = path
        .file_name()
        .is_none_or(|n| n.as_encoded_bytes().starts_with(b"."));
    let extension = path.extension().and_then(|e| e.to_str());
    let is = |known: &[&str]| {
        !hidden && extension.is_some_and(|e| known.iter().any(|k| k.eq_ignore_ascii_case(e)))
    };
    if is(AUDIO_EXTENSIONS) {
        DroppedKind::Audio
    } else if is(PICTURE_EXTENSIONS) {
        DroppedKind::Picture
    } else if is(DOCUMENT_EXTENSIONS) {
        DroppedKind::Document
    } else {
        DroppedKind::Unsupported
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Picked;
    use DroppedKind::*;

    fn folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        for name in [
            "b.MP3",
            "a.wav",
            "notes.txt",
            "photo.JPG",
            "app.exe",
            "._a.wav",
            "deep/c.mov",
            "x.mp3/y.flac",
            "empty/z.txt",
        ] {
            let path = dir.path().join(name);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"x").unwrap();
        }
        dir
    }

    fn sorted(paths: &[PathBuf]) -> Vec<(DroppedKind, String)> {
        let items = sort(paths).0;
        items.into_iter().map(|i| (i.kind, i.name)).collect()
    }

    fn named(kind: DroppedKind, name: &str) -> (DroppedKind, String) {
        (kind, name.to_owned())
    }

    #[test]
    fn a_folder_gives_the_audio_directly_in_it() {
        let dir = folder();
        assert_eq!(
            sorted(&[dir.path().into()]),
            [named(Audio, "a.wav"), named(Audio, "b.MP3")]
        );
        let empty = sorted(&[dir.path().join("empty")]);
        assert_eq!(empty, [named(Unsupported, "empty")]);
    }

    #[test]
    fn everything_is_sorted_by_kind_and_taken_only_once() {
        let dir = folder();
        let at = |name: &str| dir.path().join(name);
        let dropped = [
            at("b.MP3"),
            at("notes.txt"),
            at("photo.JPG"),
            at("app.exe"),
            at("._a.wav"),
            at("missing.wav"),
            at("deep/c.mov"),
            at("b.MP3"),
            dir.path().into(),
        ];
        assert_eq!(
            sorted(&dropped),
            [
                named(Audio, "b.MP3"),
                named(Document, "notes.txt"),
                named(Picture, "photo.JPG"),
                named(Unsupported, "app.exe"),
                named(Unsupported, "._a.wav"),
                named(Unsupported, "missing.wav"),
                named(Audio, "c.mov"),
                named(Audio, "a.wav"),
            ]
        );
    }

    #[test]
    fn only_dropped_files_that_can_be_used_may_be_read() {
        let dir = folder();
        let mut picked = Picked::default();
        let files = sort(&[dir.path().into(), dir.path().join("app.exe")]).1;
        let names = picked.add(files);
        assert_eq!(names.len(), 2);
        assert!(names.iter().all(|n| picked.allows(Path::new(n))));
        for other in ["deep/c.mov", "notes.txt", "app.exe"] {
            assert!(!picked.allows(&dir.path().join(other)));
        }
    }

    #[test]
    fn only_web_addresses_are_links() {
        let link = web_link(" https://a.example/x \n", Some(" The\n page ")).unwrap();
        assert_eq!((link.kind, link.name.as_str()), (Link, "The page"));
        assert_eq!(link.path, "https://a.example/x");
        assert_eq!(
            web_link("https://a.example/x", None).unwrap().name,
            "https://a.example/x"
        );
        for other in [
            "some words",
            "see https://a.example",
            "file:///etc/passwd",
            "javascript:alert(1)",
            "https://me:secret@a.example",
            "",
        ] {
            assert_eq!(web_link(other, Some("x")), None, "{other}");
        }
    }

    #[test]
    fn a_drag_is_told_in_steps_and_ends() {
        let mut drag = Drag::default();
        let start = Instant::now();
        let number = drag.start((1.0, 1.0));
        // Nothing is known of the files yet.
        assert_eq!(drag.moved((2.0, 2.0), start), None);
        let shown = drag.known(number, vec![Picture]).unwrap();
        assert_eq!((shown.x, shown.y), (2.0, 2.0));
        assert_eq!(drag.moved((3.0, 3.0), start + PAUSE / 2), None);
        assert_eq!(drag.moved((4.0, 4.0), start + PAUSE).unwrap().x, 4.0);
        // The answer about files that have left already.
        drag.start((0.0, 0.0));
        assert_eq!(drag.known(number, vec![Picture]), None);
        assert_eq!(drag.moved((5.0, 5.0), start + PAUSE * 3), None);
    }
}
