//! Models FluidVoice has downloaded in formats of its own: folders of Core ML
//! or Metal files, which md-worker-fluid runs.

use super::files::{sha256, storage, Files, IMPORTED_PREFIX};
use super::import::install;
use super::nearby::{children, FLUID_VOICE};
use crate::catalogue::{self, Entry};
use md_types::{
    AppError, CancelToken, ErrorCode, ModelDescriptor, ModelFile, ModelPurpose, Result,
};
use md_worker_core::fluid::{options, Kind, Options};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// A model has a few dozen files.
const MAX_FILES: usize = 200;
const MAX_DEPTH: usize = 4;
const PREPARE_LIMIT: Duration = Duration::from_secs(120);
/// The worker is linked against parts of this version, and not tested before.
const OLDEST_MACOS: u32 = 26;
/// The one kind that must be prepared, and what it is called afterwards.
const PACKAGE: &str = "nemotron_3_diarization.mlpackage";
const PREPARED: &str = "speakers.mlmodelc";

pub struct Package {
    pub kind: Kind,
    pub name: &'static str,
    pub folder: PathBuf,
    pub bytes: u64,
    maker: &'static str,
    license: &'static str,
    summary: &'static str,
    files: Vec<String>,
}

struct Known {
    folder: &'static str,
    kind: Kind,
    name: &'static str,
    maker: &'static str,
    license: &'static str,
    summary: &'static str,
}

const PARAKEET_PARTS: &[&str] = &[
    "Preprocessor.mlmodelc/coremldata.bin",
    "Encoder.mlmodelc/coremldata.bin",
    "Decoder.mlmodelc/coremldata.bin",
    "JointDecision.mlmodelc/coremldata.bin",
];
const COHERE_PARTS: &[&str] = &[
    "cohere_v2.json",
    "index.json",
    "weights.bin",
    "tokenizer.json",
];
const SPEAKER_PARTS: &[&str] = &["learnable_sil_emb.f32"];

const COHERE: &str =
    "Very quick and accurate for meetings held in English. It does not know Indian languages.";
const ENGLISH: &str = "Very quick, for meetings held only in English.";

const KNOWN: &[Known] = &[
    Known {
        folder: "FluidAudio/Models/cohere-asr-v2-2b-metal-q4b16",
        kind: Kind::Cohere2,
        name: "Cohere Transcribe 2",
        maker: "Cohere",
        license: "Apache-2.0",
        summary: COHERE,
    },
    Known {
        folder: "FluidAudio/Models/fluid-parakeet-pro-coreml",
        kind: Kind::ParakeetPro,
        name: "Fluid Parakeet Pro",
        maker: "FluidVoice, from NVIDIA Parakeet",
        license: "CC-BY-4.0",
        summary: ENGLISH,
    },
    Known {
        folder: "FluidAudio/Models/fluid-parakeet-mini-coreml",
        kind: Kind::ParakeetMini,
        name: "Fluid Parakeet Mini",
        maker: "FluidVoice, from NVIDIA Parakeet",
        license: "CC-BY-4.0",
        summary: ENGLISH,
    },
    Known {
        folder: "FluidAudio/Models/fluid-parakeet-pico-coreml",
        kind: Kind::ParakeetPico,
        name: "Fluid Parakeet Pico",
        maker: "FluidVoice, from NVIDIA Parakeet",
        license: "CC-BY-4.0",
        summary: ENGLISH,
    },
    Known {
        folder: "FluidAudio/Models/parakeet-tdt-0.6b-v3-coreml",
        kind: Kind::Parakeet3,
        name: "Parakeet v3",
        maker: "NVIDIA",
        license: "CC-BY-4.0",
        summary: "Very quick, for English and 24 other European languages.",
    },
    Known {
        folder: "FluidAudio/Models/parakeet-tdt-0.6b-v2-coreml",
        kind: Kind::Parakeet2,
        name: "Parakeet v2",
        maker: "NVIDIA",
        license: "CC-BY-4.0",
        summary: ENGLISH,
    },
    Known {
        folder: "FluidVoice/MeetingModels/nemotron-3-diarization/v1",
        kind: Kind::Nemotron3Speakers,
        name: "Nemotron 3 Speakers",
        maker: "NVIDIA",
        license: "OpenMDW-1.1",
        summary: "Finds who is speaking when, for up to eight people.",
    },
];

/// Parts of other models, which nobody would choose.
fn is_helper(folder: &str) -> bool {
    folder.contains("vad") || folder.contains("eou")
}

/// The models that can be used here, and whether there are others.
pub fn find(home: &Path) -> (Vec<Package>, bool) {
    find_on(home, macos_version() >= OLDEST_MACOS)
}

fn macos_version() -> u32 {
    let mut text = [0u8; 32];
    let mut length = text.len();
    // SAFETY: the kernel writes at most `length` bytes into the buffer.
    let failed = unsafe {
        libc::sysctlbyname(
            c"kern.osproductversion".as_ptr(),
            text.as_mut_ptr().cast(),
            &mut length,
            std::ptr::null_mut(),
            0,
        )
    };
    let text = std::str::from_utf8(&text).unwrap_or_default();
    let major = text.split('.').next().and_then(|v| v.parse().ok());
    major.filter(|_| failed == 0).unwrap_or(0)
}

fn find_on(home: &Path, able: bool) -> (Vec<Package>, bool) {
    let support = home.join("Library/Application Support");
    let found: Vec<Package> = KNOWN
        .iter()
        .filter(|_| able)
        .filter_map(|k| k.at(&support))
        .collect();
    let others = children(&support.join("FluidAudio/Models"))
        .iter()
        .any(|folder| {
            let name = folder.file_name().unwrap_or_default().to_string_lossy();
            folder.is_dir()
                && !name.starts_with('.')
                && !is_helper(&name)
                && !found.iter().any(|p| p.folder == *folder)
        });
    (found, others)
}

impl Known {
    /// None when it is not there, or still arriving.
    fn at(&self, support: &Path) -> Option<Package> {
        let folder = support.join(self.folder);
        let files = files(&folder)?;
        let parts = match self.kind {
            Kind::Cohere2 => COHERE_PARTS,
            Kind::Nemotron3Speakers => SPEAKER_PARTS,
            _ => PARAKEET_PARTS,
        };
        let has = |part: &str| files.iter().any(|f| f == part);
        let package =
            self.kind != Kind::Nemotron3Speakers || has(&format!("{PACKAGE}/Manifest.json"));
        if !package || !parts.iter().all(|p| has(p)) {
            return None;
        }
        let size = |f: &String| fs::metadata(folder.join(f)).map_or(0, |m| m.len());
        Some(Package {
            kind: self.kind,
            name: self.name,
            bytes: files.iter().map(size).sum(),
            maker: self.maker,
            license: self.license,
            summary: self.summary,
            files,
            folder,
        })
    }
}

/// Every file below a folder by its path from there, without hidden ones and
/// without following links. None if there is nothing, or too much.
fn files(folder: &Path) -> Option<Vec<String>> {
    fn walk(folder: &Path, prefix: &str, depth: usize, out: &mut Vec<String>) -> Option<()> {
        for path in children(folder) {
            let name = path.file_name()?.to_str()?;
            if name.starts_with('.') {
                continue;
            }
            let kind = fs::symlink_metadata(&path).ok()?.file_type();
            let inner = format!("{prefix}{name}");
            if kind.is_dir() && depth < MAX_DEPTH {
                walk(&path, &format!("{inner}/"), depth + 1, out)?;
            } else if kind.is_file() {
                out.push(inner);
            }
            if out.len() > MAX_FILES {
                return None;
            }
        }
        Some(())
    }
    let mut out = vec![];
    walk(folder, "", 0, &mut out)?;
    (!out.is_empty()).then_some(out)
}

/// The kind of an installed model, if it is one of these.
pub fn kind(entry: &Entry) -> Option<Kind> {
    let ours = entry.descriptor.runtime == "fluidaudio";
    ours.then(|| options(&entry.options).ok().map(|o| o.kind))?
}

/// Copies the model. FluidVoice keeps its own.
pub fn add(store: &Files, package: &Package, worker: &Path) -> Result<Entry> {
    let cancel = CancelToken::default();
    if package.kind != Kind::Nemotron3Speakers {
        let entry = describe(package, &package.folder, &package.files, &cancel)?;
        return place(store, &entry, &package.folder, &cancel).map(|()| entry);
    }
    let staged = store.partial(&format!("{}.prepared", package.kind.key()));
    let _ = fs::remove_dir_all(&staged);
    let result = (|| {
        store.ensure_space(package.bytes)?;
        fs::create_dir_all(&staged).map_err(storage)?;
        for part in SPEAKER_PARTS {
            fs::copy(package.folder.join(part), staged.join(part)).map_err(storage)?;
        }
        prepare(
            worker,
            &package.folder.join(PACKAGE),
            &staged.join(PREPARED),
        )?;
        let files = files(&staged).ok_or_else(unusable)?;
        let entry = describe(package, &staged, &files, &cancel)?;
        place(store, &entry, &staged, &cancel).map(|()| entry)
    })();
    let _ = fs::remove_dir_all(&staged);
    result
}

fn place(store: &Files, entry: &Entry, folder: &Path, cancel: &CancelToken) -> Result<()> {
    let names = entry.file_names();
    let sources: Vec<PathBuf> = names.iter().map(|f| folder.join(f)).collect();
    let sources: Vec<&Path> = sources.iter().map(PathBuf::as_path).collect();
    install(store, entry, &sources, true, cancel)
}

/// Has the confined worker turn the package into its final form.
fn prepare(worker: &Path, package: &Path, target: &Path) -> Result<()> {
    let mut child = Command::new(worker)
        .arg("--compile")
        .args([package, target])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| unusable())?;
    let began = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() && target.is_dir() => return Ok(()),
            Ok(None) if began.elapsed() < PREPARE_LIMIT => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(unusable());
            }
        }
    }
}

fn unusable() -> AppError {
    AppError::new(
        ErrorCode::ModelIncompatible,
        "This model could not be prepared for Meeting Desk",
    )
    .with_action("Choose another model")
}

fn describe(
    package: &Package,
    folder: &Path,
    names: &[String],
    cancel: &CancelToken,
) -> Result<Entry> {
    let mut files = Vec::with_capacity(names.len());
    let mut all = Sha256::new();
    for name in names {
        let path = folder.join(name);
        let bytes = fs::metadata(&path).map_err(storage)?.len();
        // An empty file says nothing, and a listed one must have a size.
        if bytes == 0 {
            continue;
        }
        let sha256 = sha256(&path, cancel)?;
        all.update(name.as_bytes());
        all.update(sha256.as_bytes());
        files.push(ModelFile {
            name: name.clone(),
            url: String::new(),
            sha256,
            bytes,
        });
    }
    let hash = all.finalize();
    let hash: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    let bytes: u64 = files.iter().map(|f| f.bytes).sum();
    let speech = package.kind.purpose() == ModelPurpose::SpeechToText;
    let languages = package.kind.languages().iter().map(|l| (*l).into());
    let options = Options { kind: package.kind };
    let entry = Entry {
        descriptor: ModelDescriptor {
            id: format!("{IMPORTED_PREFIX}{hash}"),
            name: format!("{} (from {FLUID_VOICE})", package.name),
            version: "unknown".into(),
            purpose: package.kind.purpose(),
            runtime: "fluidaudio".into(),
            languages: languages.collect(),
            platforms: vec![catalogue::platform()],
            memory_bytes: bytes + bytes / 5 + 300_000_000,
            gpu: true,
            word_timestamps: speech,
            phrase_by_phrase: false,
            license: package.license.into(),
            files,
            bundled: false,
            recommended: false,
            maker: package.maker.into(),
            summary: package.summary.into(),
            speed: None,
            accuracy: Default::default(),
            live: speech,
        },
        options: serde_json::to_value(options)
            .map_err(|_| AppError::internal("Settings not written"))?,
        other_file: None,
    };
    catalogue::check(&entry)?;
    Ok(entry)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn put(path: PathBuf, data: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, data).unwrap();
    }

    #[test]
    fn finds_whole_models_and_adds_a_copy() {
        let home = tempfile::tempdir().unwrap();
        let models = home
            .path()
            .join("Library/Application Support/FluidAudio/Models");
        let pro = models.join("fluid-parakeet-pro-coreml");
        for part in PARAKEET_PARTS {
            put(pro.join(part), part);
        }
        put(pro.join("Encoder.mlmodelc/weights/weight.bin"), "weights");
        put(pro.join(".fluidvoice-archive-sha256"), "x");
        // One that is still arriving, and one nobody would choose.
        put(models.join("parakeet-tdt-0.6b-v2-coreml/config.json"), "{}");
        put(models.join("silero-vad-coreml/config.json"), "{}");

        let (found, others) = find_on(home.path(), false);
        assert!(found.is_empty() && others, "not on an old macOS");
        let (found, others) = find_on(home.path(), true);
        assert_eq!(found.len(), 1);
        assert!(others, "the unfinished one cannot be used");
        fs::remove_dir_all(models.join("parakeet-tdt-0.6b-v2-coreml")).unwrap();
        assert!(!find_on(home.path(), true).1, "helpers are not mentioned");

        let store = Files::new(home.path().join("models")).unwrap();
        let entry = add(&store, &found[0], Path::new("/nowhere")).unwrap();
        assert_eq!(
            entry.descriptor.name,
            "Fluid Parakeet Pro (from FluidVoice)"
        );
        assert_eq!(kind(&entry), Some(Kind::ParakeetPro));
        assert_eq!(entry.descriptor.files.len(), 5, "hidden files stay behind");
        assert_eq!(store.imported().len(), 1);
        store.verify(&entry, &CancelToken::default()).unwrap();
        assert!(pro.join("Encoder.mlmodelc/weights/weight.bin").exists());
    }
}
