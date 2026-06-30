//! Minimal `mod.toml` support for loading LTSDK TypeScript mods.

use serde::Deserialize;
use std::fs;
use std::path::{Component, Path, PathBuf};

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
    Discovery(Box<crate::discovery::DiscoveryError>),
    LoadScript {
        id: String,
        source: ts_embed_vm::VmError,
    },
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
            Self::Discovery(source) => write!(formatter, "failed to discover mods: {source}"),
            Self::LoadScript { id, source } => {
                write!(formatter, "failed to load mod script {id}: {source}")
            }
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
    fn rejects_missing_id() {
        let error = read_manifest_error("entry = \"main.ts\"\n");

        assert!(error.to_string().contains("mod id is missing"));
    }

    #[test]
    fn rejects_empty_id() {
        let error = read_manifest_error("id = \"   \"\nentry = \"main.ts\"\n");

        assert!(error.to_string().contains("mod id is empty"));
    }

    #[test]
    fn rejects_missing_entry() {
        let error = read_manifest_error("id = \"bad\"\n");

        assert!(error.to_string().contains("mod entry is missing"));
    }

    #[test]
    fn rejects_empty_entry() {
        let error = read_manifest_error("id = \"bad\"\nentry = \"\"\n");

        assert!(error.to_string().contains("mod entry is empty"));
    }

    #[test]
    fn rejects_absolute_entry() {
        let absolute = std::env::current_dir()
            .expect("current dir")
            .join("evil.ts");
        let source = format!("id = \"bad\"\nentry = '{}'\n", absolute.display());
        let error = read_manifest_error(&source);

        assert!(error.to_string().contains("mod entry must be relative"));
    }

    #[test]
    fn rejects_entry_escape() {
        let error = read_manifest_error("id = \"bad\"\nentry = \"../evil.ts\"\n");

        assert!(error.to_string().contains("inside the mod directory"));
    }

    fn read_manifest_error(source: &str) -> ModLoadError {
        let temp = tempdir().expect("temp dir");
        fs::write(temp.path().join("mod.toml"), source).expect("write manifest");

        ModManifest::read_from_dir(temp.path()).expect_err("manifest must be invalid")
    }
}
