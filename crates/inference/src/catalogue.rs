//! The list of models the application trusts, as data.

use crate::worker::runtime;
use md_types::{AppError, ErrorCode, ModelDescriptor, ModelFile, ModelPurpose, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

const BUILT_IN: &str = include_str!("../catalogue.json");

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    #[serde(flatten)]
    pub descriptor: ModelDescriptor,
    /// Settings for the runtime adapter, which checks them.
    #[serde(default)]
    pub options: Value,
    /// The same model in a file that can be turned into ours.
    #[serde(default, rename = "otherFile", skip_serializing_if = "Option::is_none")]
    pub other_file: Option<OtherFile>,
}

/// Parakeet v3 as newer whisper.cpp versions read it, which other apps keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct OtherFile {
    pub bytes: u64,
    pub sha256: String,
}

impl Entry {
    pub fn file_names(&self) -> Vec<String> {
        self.descriptor
            .files
            .iter()
            .map(|f| f.name.clone())
            .collect()
    }

    pub fn total_bytes(&self) -> u64 {
        self.descriptor.files.iter().map(|f| f.bytes).sum()
    }
}

pub fn built_in() -> Result<Vec<Entry>> {
    parse(BUILT_IN)
}

/// Rejects the whole list if any entry is unusable.
pub fn parse(json: &str) -> Result<Vec<Entry>> {
    let entries: Vec<Entry> = serde_json::from_str(json).map_err(|_| invalid("unreadable"))?;
    let mut ids = HashSet::new();
    let mut known: HashMap<&str, (&ModelFile, ModelPurpose)> = HashMap::new();
    for entry in &entries {
        check(entry)?;
        let d = &entry.descriptor;
        if !ids.insert(d.id.as_str()) {
            return Err(invalid(&d.id));
        }
        for file in &d.files {
            // Models of one kind may share a part. It has to be the same in
            // every respect, or one of the two entries is a mistake.
            let same =
                known
                    .insert(&file.sha256, (file, d.purpose))
                    .is_none_or(|(other, purpose)| {
                        let equal = other.url == file.url && other.bytes == file.bytes;
                        equal && purpose == d.purpose && d.files.len() > 1
                    });
            if !file.url.starts_with("https://") || !same {
                return Err(invalid(&d.id));
            }
        }
    }
    Ok(entries)
}

/// Checks everything except where the files come from, so it also covers
/// imported models.
pub fn check(entry: &Entry) -> Result<()> {
    let d = &entry.descriptor;
    let mut names = HashSet::new();
    let in_folders = d.runtime == "fluidaudio";
    let files_ok = !d.files.is_empty()
        && d.files.iter().all(|f| {
            (safe_name(&f.name) || in_folders && safe_path(&f.name))
                && names.insert(f.name.as_str())
                && f.bytes > 0
                && is_sha256(&f.sha256)
        });
    if !safe_name(&d.id) || !files_ok || d.memory_bytes == 0 || d.license.is_empty() {
        return Err(invalid(&d.id));
    }
    let other = entry.other_file.as_ref();
    if other.is_some_and(|o| o.bytes == 0 || !is_sha256(&o.sha256)) {
        return Err(invalid(&d.id));
    }
    let runtime = runtime(&d.runtime, d.purpose)?;
    (runtime.check)(&entry.options, &entry.file_names())
}

fn is_sha256(text: &str) -> bool {
    let digit = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    text.len() == 64 && text.bytes().all(digit)
}

/// The models of one runtime are folders within their folder.
fn safe_path(path: &str) -> bool {
    path.split('/').count() <= 5 && path.split('/').all(safe_name)
}

/// Ids and file names become path components.
fn safe_name(name: &str) -> bool {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.".contains(&b);
    (1..=100).contains(&name.len()) && !name.starts_with('.') && name.bytes().all(plain)
}

fn invalid(id: &str) -> AppError {
    let id: String = id.chars().filter(char::is_ascii_graphic).take(60).collect();
    AppError::new(
        ErrorCode::ModelIncompatible,
        format!("The model list is not valid ({id})"),
    )
}

pub fn platform() -> String {
    format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn altered(change: impl Fn(&mut Value)) -> Result<Vec<Entry>> {
        let mut list: Value = serde_json::from_str(BUILT_IN).unwrap();
        change(&mut list[0]);
        parse(&list.to_string())
    }

    #[test]
    fn built_in_catalogue_is_valid_and_matches_the_default_settings() {
        let entries = built_in().unwrap();
        let settings = md_types::Settings::default();
        for id in [
            settings.speech_model,
            settings.speaker_model,
            settings.summary_model,
            settings.search_model,
        ] {
            assert!(entries.iter().any(|e| e.descriptor.id == id), "{id}");
        }
        assert_eq!(entries.iter().filter(|e| e.descriptor.bundled).count(), 1);
        for entry in &entries {
            let d = &entry.descriptor;
            for file in &d.files {
                assert!(!file.url.contains("/main/"), "revisions are pinned");
            }
            assert!(!d.maker.is_empty() && d.summary.ends_with('.'), "{}", d.id);
            if d.purpose == md_types::ModelPurpose::SpeechToText {
                assert!(d.speed.is_some_and(|s| s <= 100), "{}", d.id);
                assert!(d.languages.iter().all(|l| l.len() <= 3), "{}", d.id);
                // Empty when nobody has published figures for it.
                let rated = |l: &String| d.accuracy.contains_key(l);
                assert!(d.accuracy.is_empty() || d.languages.iter().all(rated));
            }
        }
    }

    #[test]
    fn a_part_may_be_shared_but_not_disagreed_about() {
        let entries = built_in().unwrap();
        let speakers = |e: &&Entry| e.descriptor.purpose == ModelPurpose::SpeakerDiarization;
        let two: Vec<_> = entries.iter().filter(speakers).collect();
        assert_eq!(two.len(), 2);
        let part = |e: &Entry| e.descriptor.files[0].sha256.clone();
        assert_eq!(part(two[0]), part(two[1]));
        // The one that lends its voice prints comes first.
        assert!(two[0].descriptor.recommended && !two[1].descriptor.recommended);

        let mut list: Value = serde_json::from_str(BUILT_IN).unwrap();
        let entry = |e: &&mut Value| e["id"] == two[1].descriptor.id.as_str();
        let shared = list.as_array_mut().unwrap().iter_mut().find(entry).unwrap();
        shared["files"][0]["url"] = "https://example.com/other".into();
        assert!(parse(&list.to_string()).is_err());
    }

    #[test]
    fn inner_folders_cannot_lead_outside() {
        assert!(safe_path("Encoder.mlmodelc/weights/weight.bin"));
        for path in ["../x", "a/../x", "/x", "a//b", "a/", ".a/b", "a/b/c/d/e/f"] {
            assert!(!safe_path(path), "{path}");
        }
    }

    #[test]
    fn unsafe_or_unusable_entries_are_refused() {
        assert!(altered(|_| ()).is_ok());
        assert!(altered(|e| e["id"] = "../escape".into()).is_err());
        assert!(
            altered(|e| e["id"] = "silero-vad".into()).is_err(),
            "duplicate id"
        );
        assert!(altered(|e| e["files"][0]["name"] = "a/b".into()).is_err());
        assert!(altered(|e| e["files"][0]["name"] = ".hidden".into()).is_err());
        assert!(altered(|e| e["files"][0]["url"] = "http://example.com/x".into()).is_err());
        assert!(altered(|e| e["files"][0]["sha256"] = "abc".into()).is_err());
        assert!(altered(|e| e["files"] = Value::Array(vec![])).is_err());
        assert!(altered(|e| e["runtime"] = "unknown".into()).is_err());
        assert!(altered(|e| e["options"]["surprise"] = 1.into()).is_err());
        assert!(parse("not json").is_err());
    }
}
