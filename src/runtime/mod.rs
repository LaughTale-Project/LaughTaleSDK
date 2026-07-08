//! Tiny runtime wrapper that wires LTSDK contracts into `RustTS`.

use crate::contracts::{
    GameTick, PlayerCharacterChanged, PlayerCharacterChangedPayload, register_ltsdk_contracts,
};
use crate::diagnostics;
use crate::discovery::{DiscoveredMod, ModDiscovery};
use crate::game;
use crate::manifest::{ModLoadError, ModManifest};
use rustts::{RustTs, ScriptRetentionPolicy, ScriptSnapshot, VmError, VmOptions};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct LtsdkRuntimeOptions {
    pub cache_dir: PathBuf,
    pub worker_threads: usize,
    pub max_scripts_per_worker: usize,
    pub discovery_cache_dir: PathBuf,
}

impl LtsdkRuntimeOptions {
    #[must_use]
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            worker_threads: 1,
            max_scripts_per_worker: 512,
            discovery_cache_dir: PathBuf::new(),
        }
    }
}

pub struct LtsdkRuntime {
    vm: RustTs,
    discovery_cache_dir: PathBuf,
}

impl LtsdkRuntime {
    pub fn new(options: LtsdkRuntimeOptions) -> Result<Self, VmError> {
        let cache_dir = options.cache_dir;
        let discovery_cache_dir = if options.discovery_cache_dir.as_os_str().is_empty() {
            cache_dir.join("discovery")
        } else {
            options.discovery_cache_dir
        };
        let vm = RustTs::new(VmOptions {
            cache_dir: cache_dir.clone(),
            worker_threads: options.worker_threads,
            max_scripts_per_worker: options.max_scripts_per_worker,
            ..VmOptions::default()
        })?;
        register_ltsdk_contracts(vm.registry())?;
        Ok(Self {
            vm,
            discovery_cache_dir,
        })
    }

    #[must_use]
    pub fn vm(&self) -> &RustTs {
        &self.vm
    }

    pub fn load_mod_dir(&self, mod_dir: impl AsRef<Path>) -> Result<ScriptSnapshot, ModLoadError> {
        let mod_dir = mod_dir.as_ref();
        let manifest = ModManifest::read_from_dir(mod_dir)?;
        let entry_path = manifest.entry_path(mod_dir);
        let id = manifest.id;
        let previous_context = game::context();
        let mut loading_context = previous_context.clone();
        loading_context.payload_roots.push(mod_dir.to_path_buf());
        loading_context.payload_roots.sort();
        loading_context.payload_roots.dedup();
        loading_context.payload_archives.sort();
        loading_context.payload_archives.dedup();
        game::set_context(loading_context);

        match self
            .load_script_project_with_prelude(id.clone(), &entry_path)
            .map_err(|source| ModLoadError::LoadScript { id, source })
        {
            Ok(snapshot) => Ok(snapshot),
            Err(error) => {
                game::set_context(previous_context);
                Err(error)
            }
        }
    }

    pub fn load_mods_from_root(
        &self,
        root: impl AsRef<Path>,
    ) -> Result<Vec<ScriptSnapshot>, ModLoadError> {
        let discovered = ModDiscovery::new(root.as_ref(), self.discovery_cache_dir.clone())
            .discover()
            .map_err(|error| ModLoadError::Discovery(Box::new(error)))?;
        let previous_context = game::context();
        let mut loading_context = previous_context.clone();
        loading_context
            .payload_roots
            .extend(discovered.payload_roots.clone());
        loading_context
            .payload_archives
            .extend(discovered.payload_archives.clone());
        loading_context.payload_roots.sort();
        loading_context.payload_roots.dedup();
        loading_context.payload_archives.sort();
        loading_context.payload_archives.dedup();
        game::set_context(loading_context);

        let mut snapshots = Vec::new();
        for discovered_mod in discovered.mods {
            let snapshot = match discovered_mod {
                DiscoveredMod::Project { id, entry, .. } => self
                    .load_script_project_with_prelude(id.clone(), &entry)
                    .map_err(|source| ModLoadError::LoadScript { id, source }),
                DiscoveredMod::GeneratedScript { id, source, .. } => self
                    .vm
                    .load_script_with_policy(
                        id.clone(),
                        with_mod_prelude(&source),
                        ScriptRetentionPolicy::DemountWhenIdle,
                    )
                    .map_err(|source| ModLoadError::LoadScript { id, source }),
            };
            match snapshot {
                Ok(snapshot) => {
                    if let Err(error) = self.unload_script_without_subscriptions(&snapshot.id) {
                        diagnostics::error(
                            "runtime",
                            format!(
                                "failed to demount idle script id={} error={error}",
                                snapshot.id
                            ),
                        );
                    }
                    snapshots.push(snapshot);
                }
                Err(error) => {
                    diagnostics::error(
                        "runtime",
                        format!("skipping mod after script load failure error={error}"),
                    );
                }
            }
        }
        Ok(snapshots)
    }

    fn unload_script_without_subscriptions(&self, script_id: &str) -> Result<bool, VmError> {
        let snapshot = self.vm.runtime_snapshot()?;
        let Some(script) = snapshot
            .scripts
            .iter()
            .find(|script| script.script_id == script_id)
        else {
            return Ok(false);
        };
        if !script.subscriptions.is_empty() {
            return Ok(false);
        }
        self.vm.unload_script(script_id.to_string())?;
        diagnostics::info("runtime", format!("demounted idle script id={script_id}"));
        Ok(true)
    }
    pub fn write_sdk_files(&self, output_dir: impl AsRef<Path>) -> Result<(), VmError> {
        self.vm.registry().write_sdk_files(output_dir)?;
        Ok(())
    }

    pub fn emit_player_character_changed(
        &self,
        payload: &PlayerCharacterChangedPayload,
    ) -> Result<(), VmError> {
        self.vm
            .emit_callback::<PlayerCharacterChanged>(payload)
            .map(|_| ())
    }

    pub fn emit_game_tick(
        &self,
        payload: &crate::contracts::GameTickPayload,
    ) -> Result<(), VmError> {
        self.vm.emit_callback::<GameTick>(payload).map(|_| ())
    }

    pub fn shutdown(self) -> Result<(), VmError> {
        self.vm.shutdown()
    }

    fn load_script_project_with_prelude(
        &self,
        id: String,
        entry_path: &Path,
    ) -> Result<ScriptSnapshot, VmError> {
        let wrapper_path = wrapper_entry_path(entry_path, &id)?;
        let source = fs::read_to_string(entry_path).map_err(VmError::from)?;
        fs::write(&wrapper_path, with_mod_prelude(&source)).map_err(VmError::from)?;
        let result = self.vm.load_script_project(id, &wrapper_path);
        let _ = fs::remove_file(&wrapper_path);
        result
    }
}

fn with_mod_prelude(source: &str) -> String {
    source.to_owned()
}

fn wrapper_entry_path(entry_path: &Path, id: &str) -> Result<PathBuf, VmError> {
    let parent = entry_path.parent().ok_or_else(|| VmError::Resolve {
        details: format!("entry has no parent directory: {}", entry_path.display()),
    })?;
    let extension = entry_path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("ts");
    Ok(parent.join(format!(
        ".ltsdk-entry-{}.{}",
        sanitize_wrapper_id(id),
        extension
    )))
}

fn sanitize_wrapper_id(id: &str) -> String {
    id.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
                character
            } else {
                '_'
            }
        })
        .collect()
}
