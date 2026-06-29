//! Minimal `mod.toml` support for loading LTSDK TypeScript mods.

use serde::Deserialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

use crate::rdb;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModManifest {
    pub id: String,
    pub name: Option<String>,
    pub version: Option<String>,
    pub entry: PathBuf,
}

impl ModManifest {
    pub fn read_from_dir(mod_dir: impl AsRef<Path>) -> Result<Self, ModLoadError> {
        let manifest_path = mod_dir.as_ref().join("mod.toml");
        let source =
            fs::read_to_string(&manifest_path).map_err(|source| ModLoadError::ReadManifest {
                path: manifest_path.clone(),
                source,
            })?;
        let raw: RawManifest =
            toml::from_str(&source).map_err(|source| ModLoadError::ParseManifest {
                path: manifest_path,
                source,
            })?;
        let manifest = raw.into_manifest()?;
        manifest.validate()?;
        Ok(manifest)
    }

    pub fn entry_path(&self, mod_dir: impl AsRef<Path>) -> PathBuf {
        mod_dir.as_ref().join(&self.entry)
    }

    fn validate(&self) -> Result<(), ModLoadError> {
        if self.id.trim().is_empty() {
            return Err(ModLoadError::InvalidManifest(String::from(
                "mod id is empty",
            )));
        }
        validate_relative_entry(&self.entry)?;
        Ok(())
    }
}

#[derive(Debug, Deserialize)]
struct RawManifest {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    entry: Option<PathBuf>,
    #[serde(rename = "mod")]
    mod_section: Option<RawModSection>,
}

#[derive(Debug, Deserialize)]
struct RawModSection {
    id: Option<String>,
    name: Option<String>,
    version: Option<String>,
    entry: Option<PathBuf>,
}

impl RawManifest {
    fn into_manifest(self) -> Result<ModManifest, ModLoadError> {
        let section = self.mod_section;
        let id = self
            .id
            .or_else(|| section.as_ref().and_then(|section| section.id.clone()))
            .ok_or_else(|| ModLoadError::InvalidManifest(String::from("mod id is missing")))?;
        let entry = self
            .entry
            .or_else(|| section.as_ref().and_then(|section| section.entry.clone()))
            .ok_or_else(|| ModLoadError::InvalidManifest(String::from("mod entry is missing")))?;
        Ok(ModManifest {
            id,
            name: self
                .name
                .or_else(|| section.as_ref().and_then(|section| section.name.clone())),
            version: self
                .version
                .or_else(|| section.as_ref().and_then(|section| section.version.clone())),
            entry,
        })
    }
}

pub fn discover_mod_dirs(root: impl AsRef<Path>) -> Vec<PathBuf> {
    let scan_root = mod_scan_root(root.as_ref());
    let Ok(entries) = fs::read_dir(scan_root) else {
        return Vec::new();
    };
    let mut mods = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file_type = entry.file_type().ok()?;
            if file_type.is_dir() && path.join("mod.toml").is_file() {
                Some(path)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    mods.sort_by_key(|path| path.to_string_lossy().to_ascii_lowercase());
    mods
}

pub fn discover_legacy_mod_dirs(root: impl AsRef<Path>) -> Vec<PathBuf> {
    let scan_root = mod_scan_root(root.as_ref());
    let Ok(entries) = fs::read_dir(scan_root) else {
        return Vec::new();
    };
    let mut mods = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let file_type = entry.file_type().ok()?;
            if file_type.is_dir()
                && !path.join("mod.toml").is_file()
                && contains_known_rdb_file(&path)
            {
                Some(path)
            } else {
                None
            }
        })
        .collect::<Vec<_>>();
    mods.sort_by_key(|path| path.to_string_lossy().to_ascii_lowercase());
    mods
}

fn mod_scan_root(root: &Path) -> PathBuf {
    if root.join("mods").is_dir() {
        root.join("mods")
    } else {
        root.to_path_buf()
    }
}

fn contains_known_rdb_file(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if contains_known_rdb_file(&path) {
                return true;
            }
        } else if file_type.is_file()
            && path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(rdb::is_known_target_name)
        {
            return true;
        }
    }
    false
}

fn validate_relative_entry(path: &Path) -> Result<(), ModLoadError> {
    if path.as_os_str().is_empty() {
        return Err(ModLoadError::InvalidManifest(String::from(
            "mod entry is empty",
        )));
    }
    if path.is_absolute() {
        return Err(ModLoadError::InvalidManifest(String::from(
            "mod entry must be relative",
        )));
    }
    if path.components().any(|component| {
        matches!(
            component,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    }) {
        return Err(ModLoadError::InvalidManifest(String::from(
            "mod entry must stay inside the mod directory",
        )));
    }
    Ok(())
}

#[derive(Debug)]
pub enum ModLoadError {
    ReadManifest {
        path: PathBuf,
        source: std::io::Error,
    },
    ParseManifest {
        path: PathBuf,
        source: toml::de::Error,
    },
    InvalidManifest(String),
    GenerateLegacyScript(std::io::Error),
    LoadScript(ts_embed_vm::VmError),
}

impl std::fmt::Display for ModLoadError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ReadManifest { path, source } => {
                write!(formatter, "failed to read {}: {source}", path.display())
            }
            Self::ParseManifest { path, source } => {
                write!(formatter, "failed to parse {}: {source}", path.display())
            }
            Self::InvalidManifest(message) => write!(formatter, "invalid mod.toml: {message}"),
            Self::GenerateLegacyScript(source) => {
                write!(formatter, "failed to generate legacy mod script: {source}")
            }
            Self::LoadScript(source) => write!(formatter, "failed to load mod script: {source}"),
        }
    }
}

impl std::error::Error for ModLoadError {}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn reads_flat_manifest() {
        let temp = tempdir().expect("temp dir");
        fs::write(
            temp.path().join("mod.toml"),
            "id = \"flat\"\nentry = \"main.ts\"\n",
        )
        .expect("write manifest");

        let manifest = ModManifest::read_from_dir(temp.path()).expect("read manifest");

        assert_eq!(manifest.id, "flat");
        assert_eq!(manifest.entry, PathBuf::from("main.ts"));
    }

    #[test]
    fn reads_section_manifest() {
        let temp = tempdir().expect("temp dir");
        fs::write(
            temp.path().join("mod.toml"),
            "[mod]\nid = \"section\"\nentry = \"src/main.ts\"\n",
        )
        .expect("write manifest");

        let manifest = ModManifest::read_from_dir(temp.path()).expect("read manifest");

        assert_eq!(manifest.id, "section");
        assert_eq!(manifest.entry, PathBuf::from("src/main.ts"));
    }

    #[test]
    fn rejects_entry_escape() {
        let temp = tempdir().expect("temp dir");
        fs::write(
            temp.path().join("mod.toml"),
            "id = \"bad\"\nentry = \"../evil.ts\"\n",
        )
        .expect("write manifest");

        let error = ModManifest::read_from_dir(temp.path()).expect_err("reject escape");

        assert!(error.to_string().contains("inside the mod directory"));
    }

    #[test]
    fn discovers_top_level_mods_or_mods_subdir() {
        let temp = tempdir().expect("temp dir");
        fs::create_dir_all(temp.path().join("mods").join("b")).expect("create b");
        fs::create_dir_all(temp.path().join("mods").join("a")).expect("create a");
        fs::write(temp.path().join("mods").join("b").join("mod.toml"), "").expect("write b");
        fs::write(temp.path().join("mods").join("a").join("mod.toml"), "").expect("write a");

        let mods = discover_mod_dirs(temp.path());

        assert_eq!(
            mods,
            vec![
                temp.path().join("mods").join("a"),
                temp.path().join("mods").join("b")
            ]
        );
    }
}
