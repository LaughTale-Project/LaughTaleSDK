//! Tiny runtime wrapper that wires LTSDK contracts into `ts-vm-embed`.

use crate::contracts::{
    GameTick, PlayerCharacterChanged, PlayerCharacterChangedPayload, register_ltsdk_contracts,
};
use crate::discovery::{DiscoveredMod, ModDiscovery};
use crate::game;
use crate::manifest::{ModLoadError, ModManifest};
use std::path::{Path, PathBuf};
use ts_embed_vm::{ScriptSnapshot, TsVm, VmError, VmOptions};

#[derive(Clone, Debug)]
pub struct LtsdkRuntimeOptions {
    pub cache_dir: PathBuf,
    pub worker_threads: usize,
    pub discovery_cache_dir: PathBuf,
}

impl LtsdkRuntimeOptions {
    #[must_use]
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            worker_threads: 1,
            discovery_cache_dir: PathBuf::new(),
        }
    }
}

pub struct LtsdkRuntime {
    vm: TsVm,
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
        let vm = TsVm::new(VmOptions {
            cache_dir: cache_dir.clone(),
            worker_threads: options.worker_threads,
            ..VmOptions::default()
        })?;
        register_ltsdk_contracts(vm.registry())?;
        Ok(Self {
            vm,
            discovery_cache_dir,
        })
    }

    #[must_use]
    pub fn vm(&self) -> &TsVm {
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
            .vm
            .load_script_project(id.clone(), entry_path)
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
                    .vm
                    .load_script_project(id.clone(), entry)
                    .map_err(|source| ModLoadError::LoadScript { id, source }),
                DiscoveredMod::GeneratedScript { id, source, .. } => self
                    .vm
                    .load_script(id.clone(), source)
                    .map_err(|source| ModLoadError::LoadScript { id, source }),
            };
            match snapshot {
                Ok(snapshot) => snapshots.push(snapshot),
                Err(error) => {
                    game::set_context(previous_context);
                    return Err(error);
                }
            }
        }
        Ok(snapshots)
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
}
