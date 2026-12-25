//! The application's side: what is installed, and handles to running models.

mod download;
mod files;
mod fluid;
mod ggml;
mod gguf;
mod import;
mod memory;
mod nearby;
mod parakeet;
mod process;
mod providers;
mod shared;

use crate::catalogue::{self, Entry};
use crate::protocol::{LoadSpec, Request};
use crate::worker::{runtime, voice_scale, Place, FLUID_WORKER};
use files::{Files, OnDisk};
use md_types::*;
use process::Process;
use providers::Provider;
use shared::Shared;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

const SILERO: &[u8] = include_bytes!("../../assets/ggml-silero-v6.2.0.bin");

pub type OnChange = Arc<dyn Fn() + Send + Sync>;

/// Installs models and hands out providers. Clones share everything.
#[derive(Clone)]
pub struct ModelManager(Arc<Inner>);

struct Inner {
    exe: PathBuf,
    files: Files,
    catalogue: Vec<Entry>,
    activity: Mutex<HashMap<String, Activity>>,
    /// Live workers by model and whether they may use the GPU.
    workers: Mutex<HashMap<(String, bool), Weak<Shared>>>,
    /// Model ids chosen in the settings last seen.
    chosen: Mutex<Vec<String>>,
    /// Files of other apps that may be parts of listed models, as last seen.
    nearby: Mutex<Vec<PathBuf>>,
}

/// A running or failed download or check.
struct Activity {
    status: ModelStatus,
    /// None once it has ended.
    cancel: Option<CancelToken>,
}

/// A worker process that has a model in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkerStats {
    pub model_id: String,
    pub pid: u32,
    pub peak_memory_bytes: u64,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ModelManager {
    /// `worker_exe` must call [`crate::worker_main`] when it is started with
    /// `--inference-worker`; normally it is the application itself. The
    /// other `md-worker-` executables are expected in the same folder.
    pub fn new(models_dir: PathBuf, worker_exe: PathBuf) -> Result<Self> {
        Self::build(models_dir, worker_exe, catalogue::built_in()?)
    }

    /// Another catalogue, for tests and measurements.
    #[doc(hidden)]
    pub fn with_catalogue(models_dir: PathBuf, worker_exe: PathBuf, json: &str) -> Result<Self> {
        Self::build(models_dir, worker_exe, catalogue::parse(json)?)
    }

    fn build(models_dir: PathBuf, exe: PathBuf, catalogue: Vec<Entry>) -> Result<Self> {
        Ok(Self(Arc::new(Inner {
            exe,
            files: Files::new(models_dir)?,
            catalogue,
            activity: Mutex::default(),
            workers: Mutex::default(),
            chosen: Mutex::default(),
            nearby: Mutex::default(),
        })))
    }

    /// Every model the user can manage. Bundled parts are left out.
    pub fn models(&self, settings: &Settings) -> Vec<ModelInfo> {
        *lock(&self.0.chosen) = vec![
            settings.speech_model.clone(),
            settings.speaker_model.clone(),
            settings.summary_model.clone(),
            settings.search_model.clone(),
        ];
        let listed = self.0.catalogue.iter().filter(|e| !e.descriptor.bundled);
        let mut all: Vec<ModelInfo> = listed.map(|e| self.info(e, false)).collect();
        all.extend(self.0.files.imported().iter().map(|e| self.info(e, true)));
        all
    }

    /// Starts in the background and returns. `on_change` is called from other
    /// threads whenever `models` would answer differently.
    pub fn download(&self, id: &str, allow_network: bool, on_change: OnChange) -> Result<()> {
        if !allow_network {
            return Err(
                AppError::new(ErrorCode::Network, "Network access is turned off")
                    .with_action("Allow it in Settings, or import the model from a file"),
            );
        }
        let entry = self
            .0
            .catalogue
            .iter()
            .find(|e| e.descriptor.id == id && !e.descriptor.bundled)
            .cloned()
            .ok_or_else(unknown)?;
        if self.0.files.state(&entry) == OnDisk::Installed {
            return Ok(());
        }
        let total_bytes = entry.total_bytes();
        let cancel = self.begin(
            id,
            ModelStatus::Downloading {
                received_bytes: 0,
                total_bytes,
            },
        )?;
        let manager = self.clone();
        std::thread::spawn(move || {
            on_change();
            let result = manager.fetch(&entry, &cancel, &on_change);
            manager.end(&entry.descriptor.id, result.err());
            on_change();
        });
        Ok(())
    }

    /// For when the user turns network access off.
    pub fn cancel_downloads(&self) {
        for activity in lock(&self.0.activity).values() {
            if let (ModelStatus::Downloading { .. }, Some(cancel)) =
                (&activity.status, &activity.cancel)
            {
                cancel.cancel();
            }
        }
    }

    /// Keeps what has arrived; the next download continues from there.
    pub fn cancel_download(&self, id: &str) {
        if let Some(Activity {
            status: ModelStatus::Downloading { .. },
            cancel: Some(cancel),
        }) = lock(&self.0.activity).get(id)
        {
            cancel.cancel();
        }
    }

    /// Installs from a file, or from a folder holding a model's files.
    pub fn import(&self, path: &Path) -> Result<ModelInfo> {
        self.import_from(path, None)
    }

    /// What other apps on this Mac have that could be used here.
    pub fn local_models(&self, home: &Path) -> LocalModels {
        self.scan(home).listed
    }

    /// Adds a model found by [`Self::local_models`]. The other app keeps its
    /// own; on the same disk the copy takes no extra space.
    pub fn add_local(&self, home: &Path, id: &str) -> Result<ModelInfo> {
        let wanted = self
            .scan(home)
            .found
            .into_iter()
            .find(|f| f.model.id == id)
            .ok_or_else(|| {
                AppError::new(ErrorCode::ModelMissing, "This model is no longer there")
                    .with_action("Look for models on this Mac again")
            })?;
        match wanted.source {
            nearby::Source::File(path) => self.import_from(&path, Some(&wanted.model.app)),
            nearby::Source::Fluid(package) => {
                let worker = self.0.exe.with_file_name(FLUID_WORKER);
                self.added(fluid::add(&self.0.files, &package, &worker)?, false)
            }
        }
    }

    fn scan(&self, home: &Path) -> nearby::Scan {
        let imported = self.0.files.imported();
        let installed = self.0.catalogue.iter().chain(&imported);
        let mut have = nearby::Have::default();
        for entry in installed.filter(|e| self.0.files.state(e) == OnDisk::Installed) {
            match fluid::kind(entry) {
                Some(kind) => have.kinds.push(kind),
                None => {
                    let own = entry.descriptor.files.iter().map(|f| f.bytes);
                    let other = entry.other_file.iter().map(|o| o.bytes);
                    have.sizes.extend(own.chain(other));
                }
            }
        }
        let scan = nearby::scan(home, &self.0.catalogue, &have);
        lock(&self.0.nearby).clone_from(&scan.parts);
        scan
    }

    /// A file with the same contents that is on this Mac already: in another
    /// model of ours, or in the folder of another app.
    fn spare(&self, file: &ModelFile, cancel: &CancelToken) -> Option<PathBuf> {
        let mut paths = Vec::new();
        for entry in &self.0.catalogue {
            let d = &entry.descriptor;
            let same = d.files.iter().find(|f| f.sha256 == file.sha256);
            if let Some(same) = same.filter(|_| self.0.files.state(entry) == OnDisk::Installed) {
                paths.push(self.0.files.dir(&d.id).join(&same.name));
            }
        }
        paths.extend(lock(&self.0.nearby).iter().cloned());
        paths
            .into_iter()
            .find(|path| files::matches(path, file, cancel).is_ok())
    }

    fn import_from(&self, path: &Path, origin: Option<&str>) -> Result<ModelInfo> {
        let spare = |file: &ModelFile| self.spare(file, &CancelToken::default());
        let (entry, trusted) =
            import::import(&self.0.files, &self.0.catalogue, path, origin, &spare)?;
        self.added(entry, trusted)
    }

    fn added(&self, entry: Entry, trusted: bool) -> Result<ModelInfo> {
        let mut activity = lock(&self.0.activity);
        if activity
            .get(&entry.descriptor.id)
            .is_some_and(|a| a.cancel.is_none())
        {
            activity.remove(&entry.descriptor.id);
        }
        drop(activity);
        Ok(self.info(&entry, !trusted))
    }

    /// Compares every file with its checksum.
    pub fn verify(&self, id: &str) -> Result<()> {
        let entry = self.entry(id)?;
        let cancel = self.begin(id, ModelStatus::Verifying)?;
        let result = self.0.files.verify(&entry, &cancel);
        self.end(id, result.clone().err());
        result
    }

    /// Deletes the model's files and any unfinished download. Only one that is
    /// working right now is refused.
    pub fn remove(&self, id: &str) -> Result<()> {
        let entry = self.entry(id)?;
        if entry.descriptor.bundled {
            return Err(unknown());
        }
        let refuse = |message: &str, action: &str| {
            Err(AppError::new(ErrorCode::InvalidState, message).with_action(action))
        };
        let mut activity = lock(&self.0.activity);
        if activity.get(id).is_some_and(|a| a.cancel.is_some()) {
            return refuse(
                "The model is busy",
                "Cancel the download, or wait for the check to finish",
            );
        }
        // A worker that has the files open would keep their space taken.
        self.unload(id)?;
        self.0.files.remove(id)?;
        activity.remove(id);
        // One that started in between ends with its current work.
        let _ = self.unload(id);
        if fluid::kind(&entry).is_some() {
            // The system's prepared copy can be larger than the model. What
            // is still needed of the others is made again in a second.
            if let Some(prepared) = md_worker_core::sandbox::prepared_models() {
                let _ = std::fs::remove_dir_all(prepared);
            }
        }
        Ok(())
    }

    /// Has the workers compile their GPU code, which the system keeps for later
    /// starts. The first time after an update takes about 10 s; that should not
    /// be while someone waits for the first words of a recording.
    pub fn warm_up(&self) {
        let mut workers: Vec<PathBuf> =
            self.0.catalogue.iter().map(|e| self.0.exe_for(e)).collect();
        workers.sort();
        workers.dedup();
        std::thread::scope(|scope| {
            for exe in workers.iter().filter(|exe| exe.is_file()) {
                scope.spawn(|| {
                    if let Ok(mut worker) = Process::spawn(exe) {
                        let wait = Duration::from_secs(120);
                        let _ =
                            worker.call(Request::Warm, &[], wait, &CancelToken::default(), None);
                    }
                });
            }
        });
    }

    /// Frees the model's memory unless it is processing something.
    pub fn unload(&self, id: &str) -> Result<()> {
        self.shared(id)
            .iter()
            .try_for_each(|worker| worker.unload_if_idle())
    }

    /// Installed models and unfinished downloads.
    pub fn disk_bytes(&self) -> u64 {
        self.0.files.disk_bytes()
    }

    /// Checks files, checksums, platform and free memory, then really loads
    /// the model in a worker.
    pub fn validate_activation(&self, id: &str) -> Result<()> {
        let entry = self.entry(id)?;
        self.verify(id)?;
        self.provider(&entry, entry.descriptor.gpu).load()
    }

    pub fn speech_to_text(&self, id: &str, gpu: bool) -> Result<Box<dyn SpeechToTextProvider>> {
        let entry = self.installed_entry(id, ModelPurpose::SpeechToText)?;
        Ok(Box::new(self.provider(&entry, gpu && entry.descriptor.gpu)))
    }

    /// Shares one worker with [`Self::embedder`] for the same model.
    pub fn diarizer(&self, id: &str) -> Result<Box<dyn SpeakerDiarizationProvider>> {
        let entry = self.installed_entry(id, ModelPurpose::SpeakerDiarization)?;
        Ok(Box::new(self.provider(&entry, entry.descriptor.gpu)))
    }

    /// A model without voice prints borrows those of another installed one.
    pub fn embedder(&self, id: &str) -> Result<Box<dyn SpeakerEmbeddingProvider>> {
        let entry = self.installed_entry(id, ModelPurpose::SpeakerDiarization)?;
        let entry = self.with_voices(&entry).unwrap_or(entry);
        Ok(Box::new(self.provider(&entry, entry.descriptor.gpu)))
    }

    /// Writes text. Load it before asking for its context size.
    pub fn text(&self, id: &str, gpu: bool) -> Result<Box<dyn TextProvider>> {
        let entry = self.installed_entry(id, ModelPurpose::Summary)?;
        Ok(Box::new(self.provider(&entry, gpu && entry.descriptor.gpu)))
    }

    /// Turns texts into vectors for searching by meaning.
    pub fn meaning(&self, id: &str, gpu: bool) -> Result<Box<dyn MeaningProvider>> {
        let entry = self.installed_entry(id, ModelPurpose::Search)?;
        Ok(Box::new(self.provider(&entry, gpu && entry.descriptor.gpu)))
    }

    /// Models of one kind that could be used now, imported ones last.
    pub fn installed(&self, purpose: ModelPurpose) -> Vec<ModelDescriptor> {
        let imported = self.0.files.imported();
        let all = self.0.catalogue.iter().chain(&imported);
        all.filter(|e| e.descriptor.purpose == purpose && self.0.ready(e).is_ok())
            .map(|e| e.descriptor.clone())
            .collect()
    }

    /// Whether [`Self::embedder`] gives voice prints for this model.
    pub fn knows_voices(&self, id: &str) -> bool {
        self.entry(id).is_ok_and(|e| self.with_voices(&e).is_some())
    }

    /// How alike the voice prints of [`Self::embedder`] come out.
    pub fn voice_scale(&self, id: &str) -> VoiceScale {
        let entry = self.entry(id).ok().and_then(|e| self.with_voices(&e));
        entry.map_or_else(VoiceScale::default, |e| voice_scale(&e.options))
    }

    fn with_voices(&self, entry: &Entry) -> Option<Entry> {
        if fluid::kind(entry).is_none() {
            return Some(entry.clone());
        }
        let able = |e: &&Entry| {
            e.descriptor.purpose == ModelPurpose::SpeakerDiarization
                && self.0.files.state(e) == OnDisk::Installed
        };
        self.0.catalogue.iter().find(able).cloned()
    }

    /// Where an installed model's files are.
    pub fn folder(&self, id: &str) -> Result<PathBuf> {
        let folder = self.0.files.dir(&self.entry(id)?.descriptor.id);
        if folder.is_dir() {
            Ok(folder)
        } else {
            Err(unknown())
        }
    }

    pub fn vad(&self) -> Result<Box<dyn VoiceActivityProvider>> {
        let bundled = |e: &&Entry| {
            e.descriptor.bundled && e.descriptor.purpose == ModelPurpose::VoiceActivity
        };
        let entry = self
            .0
            .catalogue
            .iter()
            .find(bundled)
            .cloned()
            .ok_or_else(unknown)?;
        self.unpack_bundled(&entry)?;
        Ok(Box::new(self.provider(&entry, false)))
    }

    /// Worker processes that hold a model right now.
    pub fn workers(&self) -> Vec<WorkerStats> {
        let live: Vec<_> = lock(&self.0.workers)
            .iter()
            .filter_map(|((id, _), worker)| Some((id.clone(), worker.upgrade()?)))
            .collect();
        live.into_iter()
            .filter_map(|(model_id, worker)| {
                let (pid, peak_memory_bytes) = worker.stats()?;
                Some(WorkerStats {
                    model_id,
                    pid,
                    peak_memory_bytes,
                })
            })
            .collect()
    }
}

impl ModelManager {
    fn info(&self, entry: &Entry, unverified: bool) -> ModelInfo {
        let id = &entry.descriptor.id;
        let running = lock(&self.0.activity).get(id).map(|a| a.status.clone());
        let status = running.unwrap_or_else(|| match self.0.files.state(entry) {
            OnDisk::Installed => ModelStatus::Installed,
            OnDisk::Missing => ModelStatus::NotInstalled,
            OnDisk::Changed => ModelStatus::Failed {
                message: "The model file changed on disk. Verify or reinstall it".into(),
            },
        });
        ModelInfo {
            descriptor: entry.descriptor.clone(),
            status,
            active: lock(&self.0.chosen).contains(id),
            loaded: self.shared(id).iter().any(|w| w.health() == Health::Loaded),
            unverified,
            disk_bytes: self.0.files.model_bytes(id),
        }
    }

    fn entry(&self, id: &str) -> Result<Entry> {
        let listed = self
            .0
            .catalogue
            .iter()
            .find(|e| e.descriptor.id == id)
            .cloned();
        listed
            .or_else(|| {
                self.0
                    .files
                    .imported()
                    .into_iter()
                    .find(|e| e.descriptor.id == id)
            })
            .ok_or_else(unknown)
    }

    /// The installed model that takes over when this one is removed.
    pub fn replacement(&self, settings: &Settings, id: &str) -> Option<String> {
        let models = self.models(settings);
        let purpose = models.iter().find(|m| m.descriptor.id == id)?;
        let purpose = purpose.descriptor.purpose;
        models
            .into_iter()
            .find(|m| {
                m.descriptor.purpose == purpose
                    && m.descriptor.id != id
                    && m.status == ModelStatus::Installed
            })
            .map(|m| m.descriptor.id)
    }

    fn installed_entry(&self, id: &str, purpose: ModelPurpose) -> Result<Entry> {
        let entry = self.entry(id)?;
        if entry.descriptor.purpose != purpose {
            return Err(AppError::new(
                ErrorCode::ModelIncompatible,
                format!("{} cannot do this", entry.descriptor.name),
            ));
        }
        self.0.ready(&entry)?;
        Ok(entry)
    }

    fn provider(&self, entry: &Entry, gpu: bool) -> Provider {
        let mut workers = lock(&self.0.workers);
        workers.retain(|_, worker| worker.strong_count() > 0);
        let key = (entry.descriptor.id.clone(), gpu);
        let shared = workers
            .get(&key)
            .and_then(Weak::upgrade)
            .unwrap_or_else(|| {
                let (inner, wanted) = (self.0.clone(), entry.clone());
                let prepare = Box::new(move || inner.prepare(&wanted, gpu));
                let shared = Arc::new(Shared::new(self.0.exe_for(entry), prepare));
                workers.insert(key, Arc::downgrade(&shared));
                shared
            });
        Provider::new(entry.descriptor.clone(), shared)
    }

    fn shared(&self, id: &str) -> Vec<Arc<Shared>> {
        let workers = lock(&self.0.workers);
        workers
            .iter()
            .filter(|((m, _), _)| m == id)
            .filter_map(|(_, w)| w.upgrade())
            .collect()
    }

    /// Marks the model busy, or refuses when it already is.
    fn begin(&self, id: &str, status: ModelStatus) -> Result<CancelToken> {
        let mut activity = lock(&self.0.activity);
        if activity.get(id).is_some_and(|a| a.cancel.is_some()) {
            return Err(AppError::new(ErrorCode::InvalidState, "The model is busy")
                .with_action("Wait for it to finish"));
        }
        let cancel = CancelToken::default();
        activity.insert(
            id.into(),
            Activity {
                status,
                cancel: Some(cancel.clone()),
            },
        );
        Ok(cancel)
    }

    fn end(&self, id: &str, error: Option<AppError>) {
        let mut activity = lock(&self.0.activity);
        match error {
            // What is on disk tells the rest.
            Some(error)
                if !matches!(error.code, ErrorCode::Cancelled | ErrorCode::ModelMissing) =>
            {
                let status = ModelStatus::Failed {
                    message: error.message,
                };
                activity.insert(
                    id.into(),
                    Activity {
                        status,
                        cancel: None,
                    },
                );
            }
            _ => {
                activity.remove(id);
            }
        }
    }

    fn set_status(&self, id: &str, status: ModelStatus) {
        if let Some(activity) = lock(&self.0.activity).get_mut(id) {
            activity.status = status;
        }
    }

    fn fetch(&self, entry: &Entry, cancel: &CancelToken, on_change: &OnChange) -> Result<()> {
        let id = &entry.descriptor.id;
        let staged = self.0.files.partial(id);
        fs::create_dir_all(&staged).map_err(files::storage)?;
        let total_bytes = entry.total_bytes();
        let present: u64 = fs::read_dir(&staged)
            .map_err(files::storage)?
            .flatten()
            .filter_map(|item| item.metadata().ok())
            .map(|m| m.len())
            .sum();
        self.0
            .files
            .ensure_space(total_bytes.saturating_sub(present))?;

        let downloader = download::Downloader::new();
        let mut before = 0;
        let mut told = Instant::now();
        for file in &entry.descriptor.files {
            self.take_spare(file, &staged, cancel);
            downloader.fetch(file, &staged, cancel, &mut |received| {
                let received_bytes = before + received;
                let status = if received_bytes >= total_bytes {
                    ModelStatus::Verifying
                } else {
                    ModelStatus::Downloading {
                        received_bytes,
                        total_bytes,
                    }
                };
                self.set_status(id, status);
                if told.elapsed() >= Duration::from_millis(250) || received_bytes >= total_bytes {
                    told = Instant::now();
                    on_change();
                }
            })?;
            before += file.bytes;
        }
        self.0.files.install(entry, &staged, false)
    }

    /// Puts a file that is on this Mac where the download would put it. The
    /// download then checks it, and fetches it if something was wrong.
    fn take_spare(&self, file: &ModelFile, staged: &Path, cancel: &CancelToken) {
        let target = staged.join(&file.name);
        if target.exists() {
            return;
        }
        if let Some(path) = self.spare(file, cancel) {
            if fs::copy(path, &target).is_err() {
                let _ = fs::remove_file(target);
                return;
            }
            let _ = fs::remove_file(staged.join(format!("{}.part", file.name)));
        }
    }

    fn unpack_bundled(&self, entry: &Entry) -> Result<()> {
        // Checked in full every time: it is small, and used on every meeting.
        if self.0.files.verify(entry, &CancelToken::default()).is_ok() {
            return Ok(());
        }
        let staged = self.0.files.partial(&entry.descriptor.id);
        fs::create_dir_all(&staged).map_err(files::storage)?;
        let file = &entry.descriptor.files[0];
        fs::write(staged.join(&file.name), SILERO).map_err(files::storage)?;
        files::matches(&staged.join(&file.name), file, &CancelToken::default())?;
        self.0.files.install(entry, &staged, false)
    }
}

impl Inner {
    fn exe_for(&self, entry: &Entry) -> PathBuf {
        let d = &entry.descriptor;
        match runtime(&d.runtime, d.purpose).map(|r| &r.place) {
            Ok(Place::Beside(name)) => self.exe.with_file_name(name),
            _ => self.exe.clone(),
        }
    }

    fn ready(&self, entry: &Entry) -> Result<()> {
        if !entry.descriptor.platforms.contains(&catalogue::platform()) {
            return Err(AppError::new(
                ErrorCode::ModelIncompatible,
                format!("{} does not run on this computer", entry.descriptor.name),
            ));
        }
        let exe = self.exe_for(entry);
        if exe != self.exe && !exe.is_file() {
            return Err(AppError::new(
                ErrorCode::ModelIncompatible,
                "A part of Meeting Desk that this model needs is missing",
            )
            .with_action("Install Meeting Desk again, or choose another model"));
        }
        match self.files.state(entry) {
            OnDisk::Installed => Ok(()),
            OnDisk::Missing => Err(files::missing(entry)),
            OnDisk::Changed => Err(files::corrupted()),
        }
    }

    /// When memory is short, models of ours that are only kept for later go
    /// first. macOS needs a moment to hand their memory out again.
    fn make_room(&self, needed: u64) -> Result<()> {
        const MOMENTS: u32 = 10;
        if memory::ensure(needed).is_ok() {
            return Ok(());
        }
        let loaded: Vec<_> = lock(&self.workers)
            .values()
            .filter_map(Weak::upgrade)
            .collect();
        for worker in loaded {
            // One that is working stays, and so does the one being loaded.
            let _ = worker.unload_if_idle();
        }
        for _ in 0..MOMENTS {
            if memory::ensure(needed).is_ok() {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        memory::ensure(needed)
    }

    /// Runs just before each load, because files and free memory change.
    fn prepare(&self, entry: &Entry, gpu: bool) -> Result<LoadSpec> {
        self.ready(entry)?;
        self.make_room(entry.descriptor.memory_bytes)?;
        Ok(LoadSpec {
            runtime: entry.descriptor.runtime.clone(),
            purpose: entry.descriptor.purpose,
            dir: self.files.dir(&entry.descriptor.id),
            files: entry.file_names(),
            options: entry.options.clone(),
            gpu,
        })
    }
}

fn unknown() -> AppError {
    AppError::new(ErrorCode::ModelMissing, "This model is not known")
        .with_action("Choose another model in Settings, Models")
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use shared::tests::fake_worker;

    /// Two small speech models, installed, and a worker that runs `then`.
    fn setup(then: &str) -> (tempfile::TempDir, ModelManager, [String; 2]) {
        let dir = tempfile::tempdir().unwrap();
        let exe = fake_worker(&dir, then);
        let mut catalogue = catalogue::built_in().unwrap();
        let small = catalogue
            .iter_mut()
            .filter(|e| e.descriptor.runtime == "whisper.cpp" && !e.descriptor.bundled)
            .take(2);
        let mut ids = vec![];
        for entry in small {
            let d = &mut entry.descriptor;
            let data = d.id.as_bytes();
            d.memory_bytes = 1;
            d.files[0].bytes = data.len() as u64;
            d.files[0].sha256 = Sha256::digest(data)
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect();
            ids.push(d.id.clone());
        }
        let manager = ModelManager::build(dir.path().join("models"), exe, catalogue).unwrap();
        for id in &ids {
            let path = dir.path().join("picked.bin");
            fs::write(&path, id).unwrap();
            manager.import(&path).unwrap();
        }
        let ids = ids.try_into().unwrap();
        (dir, manager, ids)
    }

    fn info(manager: &ModelManager, settings: &Settings, id: &str) -> ModelInfo {
        let mut all = manager.models(settings).into_iter();
        all.find(|m| m.descriptor.id == id).unwrap()
    }

    #[test]
    fn removing_a_model_frees_its_space() {
        let (dir, manager, [a, b]) = setup("exec /bin/sleep 60");
        let settings = Settings {
            speech_model: a.clone(),
            ..Default::default()
        };
        assert!(info(&manager, &settings, &a).disk_bytes > 0);
        assert_eq!(manager.replacement(&settings, &a).as_ref(), Some(&b));

        // Also what an interrupted download left behind.
        let partial = manager.0.files.partial(&b);
        fs::create_dir_all(&partial).unwrap();
        fs::write(partial.join("rest.part"), [0; 5000]).unwrap();
        assert!(info(&manager, &settings, &b).disk_bytes > 5000);
        manager.remove(&b).unwrap();
        let gone = info(&manager, &settings, &b);
        assert_eq!(
            (gone.status, gone.disk_bytes),
            (ModelStatus::NotInstalled, 0)
        );

        assert_eq!(manager.replacement(&settings, &a), None);

        // The chosen one may go, even while it is kept loaded for the next
        // meeting.
        let mut speech = manager.speech_to_text(&a, false).unwrap();
        speech.load().unwrap();
        assert!(info(&manager, &settings, &a).loaded);
        manager.remove(&a).unwrap();
        assert!(manager.workers().is_empty());
        assert_eq!(speech.load().unwrap_err().code, ErrorCode::ModelMissing);
        assert!(!dir.path().join("models").join(&a).exists());
        assert_eq!(manager.disk_bytes(), 0);
    }

    /// The part that both models have is the smaller one, as in reality.
    fn contents(name: &str) -> String {
        if name == "segmentation.onnx" {
            "small".into()
        } else {
            name.into()
        }
    }

    /// The files of the two speaker models replaced by small ones.
    fn two_speaker_models(dir: &tempfile::TempDir) -> (ModelManager, [Entry; 2]) {
        let mut catalogue = catalogue::built_in().unwrap();
        let speakers = |e: &&mut Entry| {
            e.descriptor.purpose == ModelPurpose::SpeakerDiarization
                && e.descriptor.runtime == "sherpa-onnx"
        };
        for entry in catalogue.iter_mut().filter(speakers) {
            for file in &mut entry.descriptor.files {
                let data = contents(&file.name);
                file.bytes = data.len() as u64;
                file.sha256 = Sha256::digest(data)
                    .iter()
                    .map(|b| format!("{b:02x}"))
                    .collect();
                // Nobody answers there.
                file.url = "https://127.0.0.1:9/none".into();
            }
        }
        let mut both = catalogue.clone();
        both.retain_mut(|e| speakers(&e));
        let exe = fake_worker(dir, "exec /bin/sleep 60");
        let manager = ModelManager::build(dir.path().join("models"), exe, catalogue).unwrap();
        (manager, both.try_into().unwrap())
    }

    #[test]
    fn a_found_speaker_model_needs_only_what_is_missing() {
        let dir = tempfile::tempdir().unwrap();
        let (manager, [usual, other]) = two_speaker_models(&dir);
        let home = dir.path().join("home");
        let models = home.join("Library/Application Support/Notes/models");
        let names = |e: &Entry| e.file_names();
        fs::create_dir_all(models.join("asr")).unwrap();
        fs::create_dir_all(models.join("voices")).unwrap();
        let theirs = models.join("voices/x.onnx");
        fs::write(&theirs, contents(&names(&other)[1])).unwrap();

        let found = manager.local_models(&home).models.remove(0);
        let missing = found.missing.unwrap();
        assert_eq!(missing.model_id, other.descriptor.id);
        assert_eq!(missing.bytes, other.descriptor.files[0].bytes);

        // The usual model brings the shared part.
        let usb = dir.path().join("usb");
        fs::create_dir(&usb).unwrap();
        for name in names(&usual) {
            fs::write(usb.join(&name), contents(&name)).unwrap();
        }
        manager.import(&usb).unwrap();
        let found = manager.local_models(&home).models.remove(0);
        assert_eq!(found.missing, None);

        // Asked to download it, everything needed is here as well.
        let id = &other.descriptor.id;
        let installed = |id: &str| info(&manager, &Settings::default(), id).status;
        manager.download(id, true, Arc::new(|| ())).unwrap();
        for _ in 0..100 {
            if installed(id) == ModelStatus::Installed {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(installed(id), ModelStatus::Installed);
        assert!(manager.local_models(&home).models.is_empty());
        manager.remove(id).unwrap();

        let added = manager.add_local(&home, &found.id).unwrap();
        assert_eq!(&added.descriptor.id, id);
        assert!(!added.unverified && theirs.exists());

        let scale = |id: &str| manager.voice_scale(id);
        assert_eq!(scale(&usual.descriptor.id), VoiceScale::default());
        assert!(scale(id).strangers > VoiceScale::default().strangers);
        assert_eq!(scale("unknown"), VoiceScale::default());
    }

    /// The tiny model without meaning is read by the program that reads the
    /// real ones, which refuses missing parts and wrong shapes.
    #[test]
    #[ignore = "needs cargo build -p md-worker-gguf"]
    fn a_converted_model_can_be_read() {
        let test = std::env::current_exe().unwrap();
        let mut folders = test.ancestors();
        let exe = folders
            .find(|f| f.join("md-worker-gguf").is_file())
            .unwrap()
            .join("app");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("any.bin");
        fs::write(&path, parakeet::tests::sample()).unwrap();
        let mut catalogue = catalogue::built_in().unwrap();
        let listed = catalogue.iter_mut().find(|e| e.other_file.is_some());
        listed.unwrap().other_file = Some(catalogue::OtherFile {
            bytes: fs::metadata(&path).unwrap().len(),
            sha256: files::sha256(&path, &CancelToken::default()).unwrap(),
        });
        let manager = ModelManager::build(dir.path().join("models"), exe, catalogue).unwrap();
        let id = manager.import(&path).unwrap().descriptor.id;
        let mut speech = manager.speech_to_text(&id, false).unwrap();
        speech.load().unwrap();
        let pcm: Vec<i16> = (0..48_000).map(|i| (i * 37 % 4000) as i16).collect();
        let options = TranscribeOptions::default();
        let heard = speech.transcribe(&pcm, &options, &CancelToken::default());
        println!("{heard:?}");
        heard.unwrap();
    }

    #[test]
    fn the_chosen_search_model_is_shown_as_in_use() {
        let (dir, manager, [speech, _]) = setup("exec /bin/sleep 60");
        fs::write(dir.path().join("md-worker-llama"), "").unwrap();
        let settings = Settings::default();
        let search = info(&manager, &settings, &settings.search_model);
        assert!(search.active);
        assert_eq!(search.descriptor.purpose, ModelPurpose::Search);

        let refused = |id: &str| manager.meaning(id, false).err().unwrap().code;
        assert_eq!(refused(&settings.search_model), ErrorCode::ModelMissing);
        assert_eq!(refused(&speech), ErrorCode::ModelIncompatible);
        assert!(manager.workers().is_empty(), "nothing was loaded for that");
    }

    #[test]
    fn a_model_kept_for_later_makes_room() {
        let (_dir, manager, [a, _]) = setup("exec /bin/sleep 60");
        let mut kept = manager.speech_to_text(&a, false).unwrap();
        kept.load().unwrap();
        assert!(manager.0.make_room(1).is_ok());
        assert_eq!(manager.workers().len(), 1, "there is room for both");
        let error = manager.0.make_room(u64::MAX).unwrap_err();
        assert_eq!(error.code, ErrorCode::InsufficientMemory);
        assert!(manager.workers().is_empty());
        kept.load().unwrap();
    }

    #[test]
    fn a_working_or_bundled_model_is_not_removed() {
        let (_dir, manager, [_, b]) = setup("exec /bin/sleep 60");
        let mut speech = manager.speech_to_text(&b, false).unwrap();
        speech.load().unwrap();
        let cancel = CancelToken::default();
        let stop = cancel.clone();
        let work = std::thread::spawn(move || {
            speech.transcribe(&[1; 16_000], &TranscribeOptions::default(), &stop)
        });
        std::thread::sleep(Duration::from_millis(300));
        let error = manager.remove(&b).unwrap_err();
        assert_eq!(error.code, ErrorCode::InvalidState);
        assert!(manager.0.files.model_bytes(&b) > 0);
        cancel.cancel();
        work.join().unwrap().unwrap_err();
        manager.remove(&b).unwrap();

        manager.vad().unwrap();
        let before = manager.disk_bytes();
        assert!(before > 0 && manager.remove("silero-vad").is_err());
        assert_eq!(manager.disk_bytes(), before);
    }
}
