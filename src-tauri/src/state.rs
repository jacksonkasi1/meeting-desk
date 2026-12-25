use crate::drops::Drag;
use crate::float::{Float, Msg};
use crate::{ai_apps, platform, tray};
use md_ai_apps::AiApps;
use md_audio::{Capture, Player};
use md_engine::{Engine, Event};
use md_inference::ModelManager;
use md_store::{SecretStore, Store};
use md_types::*;
use std::collections::HashSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
#[cfg(not(feature = "dev-harness"))]
use tauri::Manager;
use tauri::{AppHandle, Emitter};

/// Everything commands need. One per process, owned by Tauri.
pub struct App {
    pub engine: Engine,
    pub models: ModelManager,
    pub player: Arc<Player>,
    pub float: Float,
    pub ai_apps: AiApps,
    mic_test: Mutex<Option<Capture>>,
    picked: Mutex<Picked>,
    drag: Mutex<Drag>,
    _only_copy: File,
    early_notices: EarlyNotices,
}

/// What happened before the window could listen, such as a recovered
/// recording. None once the window has asked for it.
type EarlyNotices = Arc<Mutex<Option<Vec<AppError>>>>;

/// Files a person chose in the open panel or dropped onto the window. Nothing
/// else can be imported, whatever the page asks for.
#[derive(Default)]
pub struct Picked(HashSet<PathBuf>);

impl Picked {
    /// Returns the paths as the page gets them. One it could not name is left
    /// out.
    pub fn add(&mut self, files: impl IntoIterator<Item = PathBuf>) -> Vec<String> {
        let mut names = vec![];
        for file in files {
            if let Some(name) = file.to_str() {
                names.push(name.to_owned());
                self.0.insert(file);
            }
        }
        names
    }

    pub fn allows(&self, file: &Path) -> bool {
        self.0.contains(file)
    }
}

impl App {
    pub fn open(handle: &AppHandle) -> Result<Self> {
        let (data, secrets) = locations(handle)?;
        let only_copy = only_copy(&data)?;
        let store = Store::open(&data, secrets)?;
        let models_dir = data.join("models");
        let exe = std::env::current_exe()
            .map_err(|_| AppError::internal("The application could not locate itself."))?;
        let models = ModelManager::new(models_dir, exe)?;
        let early_notices: EarlyNotices = Arc::new(Mutex::new(Some(vec![])));
        let float = Float::default();
        let player = {
            let handle = handle.clone();
            Arc::new(Player::new(Arc::new(move |playback| {
                send(&handle, "playback", playback.cloned());
            })))
        };
        let events = {
            let player = player.clone();
            let float = float.clone();
            let early = early_notices.clone();
            let handle = handle.clone();
            // Keeps the Mac awake for as long as a recording is active.
            let awake = Mutex::new(None);
            Arc::new(move |event: Event| match event {
                Event::MeetingsChanged => {
                    // The meeting being played may have been deleted, or its audio erased.
                    player.check();
                    send(&handle, "meetings-changed", ());
                }
                Event::SearchIndexChanged => send(&handle, "search-index-changed", ()),
                Event::JobsChanged => {
                    send(&handle, "jobs-changed", ());
                    send(&handle, "models-changed", ());
                }
                Event::SummariesChanged => {
                    send(&handle, "summaries-changed", ());
                    send(&handle, "models-changed", ());
                }
                Event::AssistantChanged(id) => send(&handle, "assistant-changed", id),
                Event::AssistantWriting(text) => send(&handle, "assistant-writing", text),
                Event::Recording(status) => {
                    let mut awake = awake.lock().unwrap_or_else(PoisonError::into_inner);
                    match &status {
                        Some(_) if awake.is_none() => {
                            // However the recording began, it must not record what is played.
                            player.stop();
                            *awake = Some(platform::StayAwake::new());
                        }
                        None => *awake = None,
                        _ => {}
                    }
                    tray::update(&handle, status.as_ref());
                    float.recording(status.as_ref());
                    send(&handle, "recording-status", status);
                }
                Event::Dictation(event) => float.send(Msg::Dictation(event)),
                Event::Live(text) => send(&handle, "live-transcript", text),
                Event::Notice(e) => {
                    let mut early = early.lock().unwrap_or_else(PoisonError::into_inner);
                    match early.as_mut() {
                        Some(waiting) => waiting.push(e),
                        None => send(&handle, "notice", e),
                    }
                }
            })
        };
        let engine = Engine::start(store, Arc::new(models.clone()), events)?;
        let ai_apps = AiApps::new(data.join("ai-apps"), ai_apps::desk(handle, &engine));
        let warm = models.clone();
        let app = handle.clone();
        std::thread::spawn(move || {
            md_online::clean_up();
            // Only now, as it works in one of the folders cleaned up. Before
            // this state is there, the settings tell it later.
            if let Some(state) = app.try_state::<App>() {
                state.engine.prepare_voice();
            }
            warm.warm_up();
        });
        Ok(Self {
            engine,
            models,
            player,
            float,
            ai_apps,
            mic_test: Mutex::default(),
            picked: Mutex::default(),
            drag: Mutex::default(),
            _only_copy: only_copy,
            early_notices,
        })
    }

    pub fn mic_test(&self) -> MutexGuard<'_, Option<Capture>> {
        self.mic_test.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn take_early_notices(&self) -> Vec<AppError> {
        self.early_notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
            .unwrap_or_default()
    }

    /// For what goes wrong before the window can listen.
    pub fn add_early_notice(&self, notice: AppError) {
        let mut early = self
            .early_notices
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(waiting) = early.as_mut() {
            waiting.push(notice);
        }
    }

    pub fn picked(&self) -> MutexGuard<'_, Picked> {
        self.picked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn drag(&self) -> MutexGuard<'_, Drag> {
        self.drag.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Whether closing the window should leave the app in the menu bar.
    pub fn keeps_running(&self) -> bool {
        self.engine.is_busy()
            || self
                .engine
                .store
                .settings()
                .map_or(true, |s| s.close_to_menu_bar)
    }
}

/// Two copies of the app must never write to the same data. macOS already
/// brings a running app forward; this covers every other way to start one.
fn only_copy(data: &Path) -> Result<File> {
    let unavailable = |_| {
        AppError::new(
            ErrorCode::StorageUnavailable,
            "The application folder is not available.",
        )
    };
    std::fs::create_dir_all(data).map_err(unavailable)?;
    let lock = File::create(data.join("in-use")).map_err(unavailable)?;
    lock.try_lock()
        .map_err(|_| AppError::new(ErrorCode::InvalidState, "Meeting Desk is already open."))?;
    Ok(lock)
}

fn send(handle: &AppHandle, name: &str, payload: impl serde::Serialize + Clone) {
    if handle.emit(name, payload).is_err() {
        log::warn!("an update did not reach the window");
    }
}

#[cfg(not(feature = "dev-harness"))]
fn locations(handle: &AppHandle) -> Result<(PathBuf, Arc<dyn SecretStore>)> {
    let data = handle.path().app_local_data_dir().map_err(|_| {
        AppError::new(
            ErrorCode::StorageUnavailable,
            "The application folder is not available.",
        )
    })?;
    Ok((data, Arc::new(md_store::KeychainStore)))
}

#[cfg(all(feature = "dev-harness", not(debug_assertions)))]
compile_error!("dev-harness stores keys in a plain file and must never be in a release build");

#[cfg(feature = "dev-harness")]
fn locations(_: &AppHandle) -> Result<(PathBuf, Arc<dyn SecretStore>)> {
    let data = std::env::var_os("MEETING_DESK_DATA_DIR")
        .map(PathBuf::from)
        .ok_or_else(|| {
            AppError::internal("Set MEETING_DESK_DATA_DIR to use the development harness.")
        })?;
    Ok((
        data.clone(),
        Arc::new(harness::FileSecrets(data.join("dev-secrets"))),
    ))
}

#[cfg(feature = "dev-harness")]
mod harness {
    use super::*;
    use zeroize::Zeroizing;

    pub struct FileSecrets(pub PathBuf);

    impl SecretStore for FileSecrets {
        fn get(&self, name: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
            Ok(std::fs::read(self.0.join(name)).ok().map(Zeroizing::new))
        }
        fn set(&self, name: &str, value: &[u8]) -> Result<()> {
            std::fs::create_dir_all(&self.0)
                .and_then(|()| std::fs::write(self.0.join(name), value))
                .map_err(|_| AppError::internal("The development key could not be saved."))
        }
        fn delete(&self, name: &str) -> Result<()> {
            let _ = std::fs::remove_file(self.0.join(name));
            Ok(())
        }
    }
}
