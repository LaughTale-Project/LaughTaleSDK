//! Tiny runtime wrapper that wires LTSDK contracts into `ts-vm-embed`.

use crate::contracts::{
    GameTick, PlayerCharacterChanged, PlayerCharacterChangedPayload, register_ltsdk_contracts,
};
use crate::legacy;
use crate::manifest::{ModLoadError, ModManifest, discover_legacy_mod_dirs, discover_mod_dirs};
use std::path::{Path, PathBuf};
use ts_embed_vm::{ScriptSnapshot, TsVm, VmError, VmOptions};

#[derive(Clone, Debug)]
pub struct LtsdkRuntimeOptions {
    pub cache_dir: PathBuf,
    pub worker_threads: usize,
}

impl LtsdkRuntimeOptions {
    #[must_use]
    pub fn new(cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            cache_dir: cache_dir.into(),
            worker_threads: 1,
        }
    }
}

pub struct LtsdkRuntime {
    vm: TsVm,
}

fn mod_scan_root(root: &Path) -> PathBuf {
    if root.join("mods").is_dir() {
        root.join("mods")
    } else {
        root.to_path_buf()
    }
}

impl LtsdkRuntime {
    pub fn new(options: LtsdkRuntimeOptions) -> Result<Self, VmError> {
        let vm = TsVm::new(VmOptions {
            cache_dir: options.cache_dir,
            worker_threads: options.worker_threads,
            ..VmOptions::default()
        })?;
        register_ltsdk_contracts(vm.registry())?;
        Ok(Self { vm })
    }

    #[must_use]
    pub fn vm(&self) -> &TsVm {
        &self.vm
    }

    pub fn load_mod_dir(&self, mod_dir: impl AsRef<Path>) -> Result<ScriptSnapshot, ModLoadError> {
        let mod_dir = mod_dir.as_ref();
        let manifest = ModManifest::read_from_dir(mod_dir)?;
        let entry_path = manifest.entry_path(mod_dir);
        self.vm
            .load_script_project(manifest.id, entry_path)
            .map_err(ModLoadError::LoadScript)
    }

    pub fn load_mods_from_root(
        &self,
        root: impl AsRef<Path>,
    ) -> Result<Vec<ScriptSnapshot>, ModLoadError> {
        let mut snapshots = Vec::new();
        let root = root.as_ref();
        let mods_root = mod_scan_root(root);
        for mod_dir in discover_mod_dirs(root) {
            snapshots.push(self.load_mod_dir(mod_dir)?);
        }
        for mod_dir in discover_legacy_mod_dirs(root) {
            if let Some(script) = legacy::build_legacy_script(&mods_root, &mod_dir)
                .map_err(ModLoadError::GenerateLegacyScript)?
            {
                snapshots.push(
                    self.vm
                        .load_script(script.id, script.source)
                        .map_err(ModLoadError::LoadScript)?,
                );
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
