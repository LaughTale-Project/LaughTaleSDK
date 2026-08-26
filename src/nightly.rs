use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

pub struct NightlyFeatureRegistration {
    pub name: &'static str,
}

inventory::collect!(NightlyFeatureRegistration);

#[must_use]
pub fn known_nightly_features() -> Vec<&'static str> {
    inventory::iter::<NightlyFeatureRegistration>
        .into_iter()
        .map(|registration| registration.name)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub trait NightlyContract {
    const NIGHTLY_FEATURE: &'static str;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NightlyFeatures {
    enabled: BTreeSet<String>,
}

impl NightlyFeatures {
    #[must_use]
    pub fn all_disabled() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn all_enabled() -> Self {
        Self {
            enabled: known_nightly_features()
                .into_iter()
                .map(str::to_owned)
                .collect(),
        }
    }

    #[must_use]
    pub fn enabled(&self, feature: &str) -> bool {
        self.enabled.contains(feature)
    }

    pub fn load_or_create(path: impl AsRef<Path>) -> Result<Self, NightlyConfigError> {
        let path = path.as_ref();
        let source = match fs::read_to_string(path) {
            Ok(source) => source,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
            Err(source) => {
                return Err(NightlyConfigError::Read {
                    path: path.to_path_buf(),
                    source,
                });
            }
        };
        let mut document = if source.trim().is_empty() {
            toml::Value::Table(toml::Table::new())
        } else {
            toml::from_str::<toml::Value>(&source).map_err(|source| NightlyConfigError::Parse {
                path: path.to_path_buf(),
                source,
            })?
        };
        let root = document
            .as_table_mut()
            .ok_or_else(|| NightlyConfigError::Invalid {
                path: path.to_path_buf(),
                details: "root must be a TOML table".to_string(),
            })?;
        if !root.contains_key("nightly") {
            root.insert(
                "nightly".to_string(),
                toml::Value::Table(toml::Table::new()),
            );
        }
        let nightly = root
            .get_mut("nightly")
            .and_then(toml::Value::as_table_mut)
            .ok_or_else(|| NightlyConfigError::Invalid {
                path: path.to_path_buf(),
                details: "nightly must be a table".to_string(),
            })?;

        let mut enabled = BTreeSet::new();
        let mut changed = source.trim().is_empty();
        for feature in known_nightly_features() {
            let key = format!("{feature}_enable");
            match nightly.get(&key) {
                Some(toml::Value::Boolean(true)) => {
                    enabled.insert(feature.to_string());
                }
                Some(toml::Value::Boolean(false)) => {}
                Some(_) => {
                    return Err(NightlyConfigError::Invalid {
                        path: path.to_path_buf(),
                        details: format!("nightly.{key} must be a boolean"),
                    });
                }
                None => {
                    nightly.insert(key, toml::Value::Boolean(false));
                    changed = true;
                }
            }
        }

        if changed {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|source| NightlyConfigError::Write {
                    path: path.to_path_buf(),
                    source,
                })?;
            }
            let serialized = toml::to_string_pretty(&document).map_err(|source| {
                NightlyConfigError::Serialize {
                    path: path.to_path_buf(),
                    source,
                }
            })?;
            fs::write(path, serialized).map_err(|source| NightlyConfigError::Write {
                path: path.to_path_buf(),
                source,
            })?;
        }
        Ok(Self { enabled })
    }
}

#[derive(Debug)]
pub enum NightlyConfigError {
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    Parse {
        path: PathBuf,
        source: toml::de::Error,
    },
    Invalid {
        path: PathBuf,
        details: String,
    },
    Serialize {
        path: PathBuf,
        source: toml::ser::Error,
    },
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl std::fmt::Display for NightlyConfigError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Read { path, source } => {
                write!(formatter, "failed to read {}: {source}", path.display())
            }
            Self::Parse { path, source } => {
                write!(formatter, "failed to parse {}: {source}", path.display())
            }
            Self::Invalid { path, details } => {
                write!(formatter, "invalid {}: {details}", path.display())
            }
            Self::Serialize { path, source } => {
                write!(
                    formatter,
                    "failed to serialize {}: {source}",
                    path.display()
                )
            }
            Self::Write { path, source } => {
                write!(formatter, "failed to write {}: {source}", path.display())
            }
        }
    }
}

impl std::error::Error for NightlyConfigError {}

#[cfg(test)]
mod tests {
    use super::*;
    use ltsdk_macros::nightly;
    use std::fs;
    use tempfile::tempdir;

    #[nightly(feature = "mission")]
    struct ExampleNightlyContract;

    #[nightly(feature = "brand_new")]
    struct ExampleNewNightlyContract;

    #[test]
    fn attribute_exposes_the_declared_feature() {
        assert_eq!(ExampleNightlyContract::NIGHTLY_FEATURE, "mission");
    }

    #[test]
    fn load_or_create_adds_false_defaults_and_preserves_other_values() {
        let temp = tempdir().expect("temp dir");
        let path = temp.path().join("config.toml");
        fs::write(
            &path,
            "title = \"keep\"\n[nightly]\nmission_enable = true\n",
        )
        .expect("write config");

        let features = NightlyFeatures::load_or_create(&path).expect("load config");
        let rewritten = fs::read_to_string(path).expect("read config");

        assert!(features.enabled("mission"));
        assert!(!features.enabled("fx"));
        assert!(rewritten.contains("title = \"keep\""));
        assert!(rewritten.contains("fx_enable = false"));
    }

    #[test]
    fn rejects_non_boolean_switches() {
        let temp = tempdir().expect("temp dir");
        let path = temp.path().join("config.toml");
        fs::write(&path, "[nightly]\nfx_enable = \"yes\"\n").expect("write config");

        let error = NightlyFeatures::load_or_create(path).expect_err("config must be invalid");

        assert!(error.to_string().contains("fx_enable"));
    }

    #[test]
    fn annotated_feature_is_automatically_added_to_config() {
        let temp = tempdir().expect("temp dir");
        let path = temp.path().join("config.toml");

        NightlyFeatures::load_or_create(&path).expect("create config");
        let config = fs::read_to_string(path).expect("read config");

        assert!(config.contains("brand_new_enable = false"));
        assert_eq!(ExampleNewNightlyContract::NIGHTLY_FEATURE, "brand_new");
    }
}
