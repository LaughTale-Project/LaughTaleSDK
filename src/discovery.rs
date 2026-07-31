//! Mod discovery owns folders, zip packages, and generated TypeScript scripts.

use std::{
    collections::BTreeSet,
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
};

use crate::limits::{
    MAX_MOD_ZIP_ENTRIES, MAX_MOD_ZIP_TOTAL_BYTES, read_to_end_limited, validate_mod_payload_size,
};
use crate::{diagnostics, legacy, manifest::ModManifest};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiscoveredMod {
    Project {
        id: String,
        root: PathBuf,
        entry: PathBuf,
    },
    GeneratedScript {
        id: String,
        source: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiscoveryOutput {
    pub mods: Vec<DiscoveredMod>,
    pub payload_roots: Vec<PathBuf>,
    pub payload_archives: Vec<PathBuf>,
}

#[derive(Clone, Debug)]
struct PendingZipRepack {
    zip_path: PathBuf,
    script_id: String,
    source: String,
    package_root: PathBuf,
}

#[derive(Clone, Debug)]
pub struct ModDiscovery {
    root: PathBuf,
    cache_dir: PathBuf,
}

impl ModDiscovery {
    pub fn new(root: impl Into<PathBuf>, cache_dir: impl Into<PathBuf>) -> Self {
        Self {
            root: root.into(),
            cache_dir: cache_dir.into(),
        }
    }

    pub fn discover(&self) -> Result<DiscoveryOutput, DiscoveryError> {
        let mods_root = mod_scan_root(&self.root);
        let mut output = DiscoveryOutput::default();
        let mut pending_repacks = Vec::new();
        if mods_root.is_dir() {
            output.payload_roots.push(mods_root.clone());
            self.discover_directory_mods(&mods_root, &mut output)?;
            self.discover_zip_mods(&mods_root, &mut output, &mut pending_repacks)?;
        }
        if let Err(error) = reject_duplicate_mod_ids(&output.mods) {
            cleanup_pending_zip_repacks(&pending_repacks);
            return Err(error);
        }
        self.apply_pending_zip_repacks(&mods_root, pending_repacks)?;
        output.mods.sort_by(|left, right| left.id().cmp(right.id()));
        output.payload_roots.sort();
        output.payload_roots.dedup();
        output.payload_archives.sort();
        output.payload_archives.dedup();
        Ok(output)
    }

    fn discover_directory_mods(
        &self,
        mods_root: &Path,
        output: &mut DiscoveryOutput,
    ) -> Result<(), DiscoveryError> {
        let Ok(entries) = fs::read_dir(mods_root) else {
            return Ok(());
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if !file_type.is_dir() {
                continue;
            }
            if path.join("mod.toml").is_file() {
                push_project_from_manifest(&path, output);
            } else if let Some(script) = legacy::build_legacy_script(mods_root, &path)
                .map_err(DiscoveryError::LegacyScript)?
            {
                output.payload_roots.push(path.clone());
                output.mods.push(DiscoveredMod::GeneratedScript {
                    id: script.id,
                    source: script.source,
                });
            }
        }
        Ok(())
    }

    fn discover_zip_mods(
        &self,
        mods_root: &Path,
        output: &mut DiscoveryOutput,
        pending_repacks: &mut Vec<PendingZipRepack>,
    ) -> Result<(), DiscoveryError> {
        for zip_path in collect_zip_paths(mods_root) {
            let entries = read_zip_entry_names(&zip_path)?;
            if entries.iter().any(|entry| entry == "mod.toml") {
                let unpacked_root = self.unpack_zip_mod_from_root(mods_root, &zip_path)?;
                push_project_from_manifest(&unpacked_root, output);
            } else if let Some(script) = legacy::build_legacy_archive_script_from_entries(
                &zip_package_key(mods_root, &zip_path),
                &entries,
                &zip_payload_prefix(mods_root, &zip_path),
            ) {
                output.payload_archives.push(zip_path.clone());
                let generated_name = generated_ts_zip_name(&script.id);
                if !zip_entry_text_matches(&zip_path, &generated_name, &script.source)? {
                    let unpacked_root = self.unpack_zip_mod_from_root(mods_root, &zip_path)?;
                    pending_repacks.push(PendingZipRepack {
                        zip_path,
                        script_id: script.id.clone(),
                        source: script.source.clone(),
                        package_root: unpacked_root,
                    });
                }
                output.mods.push(DiscoveredMod::GeneratedScript {
                    id: script.id,
                    source: script.source,
                });
            }
        }
        Ok(())
    }

    fn apply_pending_zip_repacks(
        &self,
        _mods_root: &Path,
        pending_repacks: Vec<PendingZipRepack>,
    ) -> Result<(), DiscoveryError> {
        for pending in pending_repacks {
            self.repack_unpacked_zip_with_generated_ts(
                &pending.package_root,
                &pending.zip_path,
                &pending.script_id,
                &pending.source,
            )?;
        }
        Ok(())
    }
    fn repack_unpacked_zip_with_generated_ts(
        &self,
        package_root: &Path,
        zip_path: &Path,
        script_id: &str,
        source: &str,
    ) -> Result<PathBuf, DiscoveryError> {
        let generated_name = generated_ts_zip_name(script_id);
        if zip_entry_text_matches(zip_path, &generated_name, source)? {
            if package_root.exists() {
                fs::remove_dir_all(package_root).map_err(DiscoveryError::Io)?;
            }
            return Ok(zip_path.to_path_buf());
        }
        let generated_ts = package_root.join(&generated_name);
        if let Some(parent) = generated_ts.parent() {
            fs::create_dir_all(parent).map_err(DiscoveryError::Io)?;
        }
        fs::write(&generated_ts, source).map_err(DiscoveryError::Io)?;
        repack_directory_in_place(package_root, zip_path)?;
        fs::remove_dir_all(package_root).map_err(DiscoveryError::Io)?;
        Ok(zip_path.to_path_buf())
    }
    pub fn unpack_zip_mod(&self, zip_path: &Path) -> Result<PathBuf, DiscoveryError> {
        let mods_root = mod_scan_root(&self.root);
        let zip_path = resolve_zip_path(&mods_root, zip_path)?;
        self.unpack_zip_mod_from_root(&mods_root, &zip_path)
    }

    fn unpack_zip_mod_from_root(
        &self,
        mods_root: &Path,
        zip_path: &Path,
    ) -> Result<PathBuf, DiscoveryError> {
        let package_root = self.zip_package_root(mods_root, zip_path);
        if package_root.exists() {
            fs::remove_dir_all(&package_root).map_err(DiscoveryError::Io)?;
        }
        fs::create_dir_all(&package_root).map_err(DiscoveryError::Io)?;
        unpack_zip(zip_path, &package_root)?;
        Ok(package_root)
    }

    pub fn repack_zip_with_generated_ts(
        &self,
        zip_path: &Path,
        script_id: &str,
        source: &str,
    ) -> Result<PathBuf, DiscoveryError> {
        let mods_root = mod_scan_root(&self.root);
        let zip_path = resolve_zip_path(&mods_root, zip_path)?;
        self.repack_zip_with_generated_ts_from_root(&mods_root, &zip_path, script_id, source)
    }

    fn repack_zip_with_generated_ts_from_root(
        &self,
        mods_root: &Path,
        zip_path: &Path,
        script_id: &str,
        source: &str,
    ) -> Result<PathBuf, DiscoveryError> {
        let generated_name = generated_ts_zip_name(script_id);
        if zip_entry_text_matches(zip_path, &generated_name, source)? {
            return Ok(zip_path.to_path_buf());
        }
        let package_root = self.unpack_zip_mod_from_root(mods_root, zip_path)?;
        let generated_ts = package_root.join(&generated_name);
        if let Some(parent) = generated_ts.parent() {
            fs::create_dir_all(parent).map_err(DiscoveryError::Io)?;
        }
        fs::write(&generated_ts, source).map_err(DiscoveryError::Io)?;
        repack_directory_in_place(&package_root, zip_path)?;
        Ok(zip_path.to_path_buf())
    }

    fn zip_package_root(&self, mods_root: &Path, zip_path: &Path) -> PathBuf {
        self.cache_dir.join(zip_package_key(mods_root, zip_path))
    }
}

impl DiscoveredMod {
    pub fn id(&self) -> &str {
        match self {
            Self::Project { id, .. } | Self::GeneratedScript { id, .. } => id,
        }
    }

    pub fn is_project(&self) -> bool {
        matches!(self, Self::Project { .. })
    }

    pub fn is_generated_script(&self) -> bool {
        matches!(self, Self::GeneratedScript { .. })
    }
}

impl DiscoveryOutput {
    pub fn script_count(&self) -> usize {
        self.mods.len()
    }

    pub fn project_count(&self) -> usize {
        self.mods.iter().filter(|entry| entry.is_project()).count()
    }

    pub fn generated_script_count(&self) -> usize {
        self.mods
            .iter()
            .filter(|entry| entry.is_generated_script())
            .count()
    }
}

#[derive(Debug)]
pub enum DiscoveryError {
    Io(std::io::Error),
    Zip(zip::result::ZipError),
    Manifest(crate::manifest::ModLoadError),
    LegacyScript(std::io::Error),
    UnsafeZipEntry(String),
    DuplicateModId(String),
    UnsafeZipPath(String),
    ResourceLimit(String),
}

impl std::fmt::Display for DiscoveryError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(source) => write!(formatter, "discovery io failed: {source}"),
            Self::Zip(source) => write!(formatter, "zip package failed: {source}"),
            Self::Manifest(source) => write!(formatter, "manifest discovery failed: {source}"),
            Self::LegacyScript(source) => {
                write!(formatter, "legacy script generation failed: {source}")
            }
            Self::UnsafeZipEntry(entry) => write!(formatter, "unsafe zip entry: {entry}"),
            Self::DuplicateModId(id) => write!(formatter, "duplicate discovered mod id: {id}"),
            Self::UnsafeZipPath(path) => write!(formatter, "unsafe zip path: {path}"),
            Self::ResourceLimit(reason) => {
                write!(formatter, "mod package resource limit: {reason}")
            }
        }
    }
}

impl std::error::Error for DiscoveryError {}

fn cleanup_pending_zip_repacks(pending_repacks: &[PendingZipRepack]) {
    for pending in pending_repacks {
        if pending.package_root.exists() {
            let _ = fs::remove_dir_all(&pending.package_root);
        }
    }
}

fn reject_duplicate_mod_ids(mods: &[DiscoveredMod]) -> Result<(), DiscoveryError> {
    let mut seen = BTreeSet::new();
    for discovered_mod in mods {
        let id = discovered_mod.id();
        if !seen.insert(id.to_string()) {
            return Err(DiscoveryError::DuplicateModId(id.to_string()));
        }
    }
    Ok(())
}
fn resolve_zip_path(mods_root: &Path, zip_path: &Path) -> Result<PathBuf, DiscoveryError> {
    if zip_path.is_absolute() {
        if zip_path.starts_with(mods_root) {
            return Ok(zip_path.to_path_buf());
        }
        return Err(DiscoveryError::UnsafeZipPath(
            zip_path.display().to_string(),
        ));
    }

    let mut relative = PathBuf::new();
    for component in zip_path.components() {
        match component {
            Component::CurDir => {}
            Component::Normal(part) => relative.push(part),
            _ => {
                return Err(DiscoveryError::UnsafeZipPath(
                    zip_path.display().to_string(),
                ));
            }
        }
    }
    Ok(mods_root.join(relative))
}
fn push_project_from_manifest(mod_dir: &Path, output: &mut DiscoveryOutput) {
    match project_from_manifest(mod_dir) {
        Ok(project) => {
            output.payload_roots.push(mod_dir.to_path_buf());
            output.mods.push(project);
        }
        Err(error) => diagnostics::error(
            "discovery",
            format!(
                "skipping mod after manifest read failure path={} error={error}",
                mod_dir.display()
            ),
        ),
    }
}

fn project_from_manifest(mod_dir: &Path) -> Result<DiscoveredMod, DiscoveryError> {
    let manifest = ModManifest::read_from_dir(mod_dir).map_err(DiscoveryError::Manifest)?;
    let entry = manifest.entry_path(mod_dir);
    Ok(DiscoveredMod::Project {
        id: manifest.id,
        entry,
        root: mod_dir.to_path_buf(),
    })
}

fn generated_ts_zip_name(script_id: &str) -> String {
    format!(".ltsdk-generated/{}.ts", sanitize_file_name(script_id))
}

fn zip_payload_prefix(mods_root: &Path, zip_path: &Path) -> String {
    let relative = zip_path.strip_prefix(mods_root).unwrap_or(zip_path);
    let archive = relative_path_to_zip_name(relative).unwrap_or_else(|| zip_package_stem(zip_path));
    format!("zip:{archive}")
}

fn zip_entry_text_matches(
    zip_path: &Path,
    entry_name: &str,
    expected: &str,
) -> Result<bool, DiscoveryError> {
    let file = File::open(zip_path).map_err(DiscoveryError::Io)?;
    let mut archive = zip::ZipArchive::new(file).map_err(DiscoveryError::Zip)?;
    validate_zip_limits(&mut archive)?;
    let mut entry = match archive.by_name(entry_name) {
        Ok(entry) => entry,
        Err(zip::result::ZipError::FileNotFound) => return Ok(false),
        Err(error) => return Err(DiscoveryError::Zip(error)),
    };
    validate_mod_payload_size(entry.size(), entry_name).map_err(DiscoveryError::ResourceLimit)?;
    let entry_size = entry.size();
    let current =
        read_to_end_limited(&mut entry, entry_size, entry_name).map_err(DiscoveryError::Io)?;
    Ok(std::str::from_utf8(&current).is_ok_and(|current| current == expected))
}

fn read_zip_entry_names(zip_path: &Path) -> Result<Vec<String>, DiscoveryError> {
    let file = File::open(zip_path).map_err(DiscoveryError::Io)?;
    let mut archive = zip::ZipArchive::new(file).map_err(DiscoveryError::Zip)?;
    validate_zip_limits(&mut archive)?;
    let mut entries = Vec::with_capacity(archive.len());
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(DiscoveryError::Zip)?;
        let Some(path) = safe_zip_entry_path(entry.name()) else {
            return Err(DiscoveryError::UnsafeZipEntry(entry.name().to_string()));
        };
        if !entry.is_dir() {
            entries.push(
                relative_path_to_zip_name(&path)
                    .ok_or_else(|| DiscoveryError::UnsafeZipEntry(entry.name().to_string()))?,
            );
        }
    }
    Ok(entries)
}
fn zip_package_stem(zip_path: &Path) -> String {
    sanitize_file_name(
        zip_path
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("mod_zip"),
    )
}

fn zip_package_key(mods_root: &Path, zip_path: &Path) -> String {
    let relative = zip_path.strip_prefix(mods_root).unwrap_or(zip_path);
    let mut parts = relative
        .components()
        .filter_map(|component| match component {
            Component::Normal(value) => value.to_str().map(ToOwned::to_owned),
            _ => None,
        })
        .collect::<Vec<_>>();

    if let Some(last) = parts.last_mut()
        && let Some(stem) = Path::new(last).file_stem().and_then(|stem| stem.to_str())
    {
        *last = stem.to_string();
    }

    let key = parts
        .into_iter()
        .map(|part| sanitize_file_name(&part))
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("__");

    if key.is_empty() {
        zip_package_stem(zip_path)
    } else {
        key
    }
}

fn mod_scan_root(root: &Path) -> PathBuf {
    if root.join("mods").is_dir() {
        root.join("mods")
    } else {
        root.to_path_buf()
    }
}

fn collect_zip_paths(root: &Path) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    collect_zip_paths_into(root, root.join("mod.toml").is_file(), &mut paths);
    paths.sort_by_key(|path| path.to_string_lossy().to_ascii_lowercase());
    paths
}

fn collect_zip_paths_into(root: &Path, inside_project_mod: bool, paths: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            if !inside_project_mod {
                collect_zip_paths_into(&path, path.join("mod.toml").is_file(), paths);
            }
        } else if !inside_project_mod
            && file_type.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
        {
            paths.push(path);
        }
    }
}

fn unpack_zip(zip_path: &Path, output_root: &Path) -> Result<(), DiscoveryError> {
    let file = File::open(zip_path).map_err(DiscoveryError::Io)?;
    let mut archive = zip::ZipArchive::new(file).map_err(DiscoveryError::Zip)?;
    validate_zip_limits(&mut archive)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(DiscoveryError::Zip)?;
        let Some(relative) = safe_zip_entry_path(entry.name()) else {
            return Err(DiscoveryError::UnsafeZipEntry(entry.name().to_string()));
        };
        let out_path = output_root.join(relative);
        if entry.is_dir() {
            fs::create_dir_all(&out_path).map_err(DiscoveryError::Io)?;
        } else {
            validate_mod_payload_size(entry.size(), entry.name())
                .map_err(DiscoveryError::ResourceLimit)?;
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent).map_err(DiscoveryError::Io)?;
            }
            let mut output = File::create(&out_path).map_err(DiscoveryError::Io)?;
            std::io::copy(&mut entry, &mut output).map_err(DiscoveryError::Io)?;
        }
    }
    Ok(())
}

fn validate_zip_limits<R: Read + std::io::Seek>(
    archive: &mut zip::ZipArchive<R>,
) -> Result<(), DiscoveryError> {
    if archive.len() > MAX_MOD_ZIP_ENTRIES {
        return Err(DiscoveryError::ResourceLimit(format!(
            "zip has too many entries: {} (max {MAX_MOD_ZIP_ENTRIES})",
            archive.len()
        )));
    }
    let mut total = 0_u64;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(DiscoveryError::Zip)?;
        if entry.is_dir() {
            continue;
        }
        validate_mod_payload_size(entry.size(), entry.name())
            .map_err(DiscoveryError::ResourceLimit)?;
        total = total.checked_add(entry.size()).ok_or_else(|| {
            DiscoveryError::ResourceLimit("zip uncompressed size overflow".to_string())
        })?;
        if total > MAX_MOD_ZIP_TOTAL_BYTES {
            return Err(DiscoveryError::ResourceLimit(format!(
                "zip is too large: {total} bytes exceeds {MAX_MOD_ZIP_TOTAL_BYTES} bytes"
            )));
        }
    }
    Ok(())
}

fn write_zip_from_directory(root: &Path, output_zip: &Path) -> Result<(), DiscoveryError> {
    if let Some(parent) = output_zip.parent() {
        fs::create_dir_all(parent).map_err(DiscoveryError::Io)?;
    }
    let file = File::create(output_zip).map_err(DiscoveryError::Io)?;
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for path in collect_files(root) {
        let relative = path
            .strip_prefix(root)
            .map_err(|_| DiscoveryError::UnsafeZipEntry(path.display().to_string()))?;
        let name = relative_path_to_zip_name(relative)
            .ok_or_else(|| DiscoveryError::UnsafeZipEntry(path.display().to_string()))?;
        writer
            .start_file(name, options)
            .map_err(DiscoveryError::Zip)?;
        let mut input = File::open(&path).map_err(DiscoveryError::Io)?;
        let mut bytes = Vec::new();
        input.read_to_end(&mut bytes).map_err(DiscoveryError::Io)?;
        writer.write_all(&bytes).map_err(DiscoveryError::Io)?;
    }
    writer.finish().map_err(DiscoveryError::Zip)?;
    Ok(())
}

fn repack_directory_in_place(root: &Path, output_zip: &Path) -> Result<(), DiscoveryError> {
    let temp_zip = temporary_repack_path(output_zip);
    if temp_zip.exists() {
        fs::remove_file(&temp_zip).map_err(DiscoveryError::Io)?;
    }
    if let Err(error) = write_zip_from_directory(root, &temp_zip) {
        let _ = fs::remove_file(&temp_zip);
        return Err(error);
    }
    match fs::rename(&temp_zip, output_zip) {
        Ok(()) => Ok(()),
        Err(_) if output_zip.exists() => {
            fs::remove_file(output_zip).map_err(DiscoveryError::Io)?;
            fs::rename(&temp_zip, output_zip).map_err(|rename_error| {
                let _ = fs::remove_file(&temp_zip);
                DiscoveryError::Io(rename_error)
            })
        }
        Err(error) => {
            let _ = fs::remove_file(&temp_zip);
            Err(DiscoveryError::Io(error))
        }
    }
}

fn temporary_repack_path(output_zip: &Path) -> PathBuf {
    let file_name = output_zip
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("mod.zip");
    output_zip.with_file_name(format!("{file_name}.ltsdk-tmp"))
}

fn collect_files(root: &Path) -> Vec<PathBuf> {
    let mut files = Vec::new();
    collect_files_into(root, &mut files);
    files.sort_by_key(|path| path.to_string_lossy().to_ascii_lowercase());
    files
}

fn collect_files_into(root: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            collect_files_into(&path, files);
        } else if file_type.is_file() {
            files.push(path);
        }
    }
}

fn safe_zip_entry_path(name: &str) -> Option<PathBuf> {
    let normalized = name.replace('\\', "/");
    if normalized.as_bytes().get(1) == Some(&b':')
        && normalized
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
    {
        return None;
    }
    let path = Path::new(&normalized);
    if path.is_absolute() {
        return None;
    }
    let mut output = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(value) => output.push(value),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    Some(output)
}

fn relative_path_to_zip_name(path: &Path) -> Option<String> {
    Some(
        path.components()
            .map(|component| match component {
                Component::Normal(value) => value.to_str(),
                _ => None,
            })
            .collect::<Option<Vec<_>>>()?
            .join("/"),
    )
}

fn sanitize_file_name(value: &str) -> String {
    let mut output = String::with_capacity(value.len());
    for character in value.chars() {
        if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
            output.push(character);
        } else {
            output.push('_');
        }
    }
    if output.is_empty() {
        "mod".to_string()
    } else {
        output
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn discovery_loads_directory_projects_and_legacy_scripts() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        let project = mods.join("project_mod");
        let legacy_dir = mods.join("legacy_skin").join("CharacterEditor");
        fs::create_dir_all(&project).expect("project dir");
        fs::create_dir_all(&legacy_dir).expect("legacy dir");
        fs::write(
            project.join("mod.toml"),
            "id = \"project_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("manifest");
        fs::write(
            project.join("main.ts"),
            "export function ok() { return true; }\n",
        )
        .expect("ts");
        fs::write(
            legacy_dir.join("MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"),
            [1, 2, 3],
        )
        .expect("legacy payload");

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("discover");

        assert_eq!(
            output
                .mods
                .iter()
                .map(DiscoveredMod::id)
                .collect::<Vec<_>>(),
            vec!["legacy_legacy_skin", "project_mod"]
        );
        assert!(output.payload_roots.contains(&mods));
    }

    #[test]
    fn discovery_skips_directory_project_with_invalid_manifest() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        let valid = mods.join("valid_mod");
        let invalid = mods.join("old_manifest_mod");
        fs::create_dir_all(&valid).expect("valid dir");
        fs::create_dir_all(&invalid).expect("invalid dir");
        fs::write(
            valid.join("mod.toml"),
            "id = \"valid_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("valid manifest");
        fs::write(valid.join("main.ts"), "export const ok = true;\n").expect("valid ts");
        fs::write(
            invalid.join("mod.toml"),
            "[mod]\nid = \"old_manifest_mod\"\nname = \"Old Manifest\"\n\n[entry]\nfile = \"main.js\"\n",
        )
        .expect("invalid manifest");
        fs::write(invalid.join("main.js"), "export const old = true;\n").expect("old js");

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("invalid manifest should be skipped");

        assert_eq!(
            output
                .mods
                .iter()
                .map(DiscoveredMod::id)
                .collect::<Vec<_>>(),
            vec!["valid_mod"]
        );
    }
    #[test]
    fn discovery_rejects_duplicate_mod_ids() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        let first = mods.join("first_mod");
        let second = mods.join("second_mod");
        fs::create_dir_all(&first).expect("first dir");
        fs::create_dir_all(&second).expect("second dir");
        fs::write(
            first.join("mod.toml"),
            "id = \"same_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("first manifest");
        fs::write(first.join("main.ts"), "export const ok = true;\n").expect("first ts");
        fs::write(
            second.join("mod.toml"),
            "id = \"same_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("second manifest");
        fs::write(second.join("main.ts"), "export const ok = true;\n").expect("second ts");

        let error = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect_err("duplicate ids must fail discovery");

        assert!(matches!(error, DiscoveryError::DuplicateModId(id) if id == "same_mod"));
    }
    #[test]
    fn duplicate_mod_ids_do_not_repack_legacy_zip() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        let legacy_dir = mods.join("same").join("CharacterEditor");
        fs::create_dir_all(&legacy_dir).expect("legacy dir");
        fs::write(
            legacy_dir.join("MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"),
            [1, 2, 3],
        )
        .expect("legacy payload");
        let zip_path = mods.join("same.zip");
        write_zip(
            &zip_path,
            &[(
                "CharacterEditor/MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t",
                b"abc".as_slice(),
            )],
        );

        let error = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect_err("duplicate ids must fail discovery");

        assert!(matches!(error, DiscoveryError::DuplicateModId(id) if id == "legacy_same"));
        assert_zip_missing(&zip_path, ".ltsdk-generated/legacy_same.ts");
        assert!(
            !temp
                .path()
                .join("cache")
                .join("discovery")
                .join("same")
                .exists()
        );
    }
    #[test]
    fn unpack_zip_mod_accepts_path_relative_to_mods_root() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("legacy.zip");
        write_zip(&zip_path, &[("readme.txt", b"hello".as_slice())]);

        let unpacked = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .unpack_zip_mod(Path::new("legacy.zip"))
            .expect("unpack relative zip");

        assert_eq!(
            unpacked,
            temp.path().join("cache").join("discovery").join("legacy")
        );
        assert_eq!(
            fs::read(unpacked.join("readme.txt")).expect("read unpacked"),
            b"hello"
        );
    }
    #[test]
    fn repack_zip_with_generated_ts_accepts_path_relative_to_mods_root() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("legacy.zip");
        write_zip(&zip_path, &[("readme.txt", b"hello".as_slice())]);

        let rewritten = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .repack_zip_with_generated_ts(Path::new("legacy.zip"), "legacy_manual", "export {};")
            .expect("repack relative zip");

        assert_eq!(rewritten, zip_path);
        assert_zip_entry_eq(&zip_path, "readme.txt", b"hello");
        assert_zip_contains(&zip_path, ".ltsdk-generated/legacy_manual.ts");
    }

    #[test]
    fn unpack_zip_mod_rejects_absolute_paths_outside_mods_root() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let outside_zip = temp.path().join("outside.zip");
        write_zip(&outside_zip, &[("readme.txt", b"hello".as_slice())]);

        let error = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .unpack_zip_mod(&outside_zip)
            .expect_err("absolute path outside mods must fail");

        assert!(
            matches!(error, DiscoveryError::UnsafeZipPath(path) if path == outside_zip.display().to_string())
        );
    }
    #[test]
    fn unpack_zip_mod_rejects_relative_paths_that_escape_mods_root() {
        let temp = tempdir().expect("temp dir");
        let error = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .unpack_zip_mod(Path::new("../legacy.zip"))
            .expect_err("relative traversal must fail");

        assert!(matches!(error, DiscoveryError::UnsafeZipPath(path) if path == "../legacy.zip"));
    }
    #[test]
    fn unpack_zip_mod_clears_stale_cached_files() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("legacy.zip");
        write_zip(
            &zip_path,
            &[(
                "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
                b"abc".as_slice(),
            )],
        );
        let discovery = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"));
        let cached_root = temp.path().join("cache").join("discovery").join("legacy");
        fs::create_dir_all(cached_root.join("CharacterEditor")).expect("cached dir");
        fs::write(cached_root.join("stale.g1t"), b"old").expect("stale file");

        let unpacked = discovery.unpack_zip_mod(&zip_path).expect("unpack zip");

        assert_eq!(unpacked, cached_root);
        assert!(
            unpacked
                .join("CharacterEditor")
                .join("MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t")
                .is_file()
        );
        assert!(!unpacked.join("stale.g1t").exists());
    }

    #[test]
    fn unpack_zip_mod_rejects_entries_that_escape_cache_root() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("evil.zip");
        write_zip(&zip_path, &[("../escape.txt", b"nope".as_slice())]);
        let discovery = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"));

        let error = discovery
            .unpack_zip_mod(&zip_path)
            .expect_err("zip traversal must fail");

        assert!(matches!(error, DiscoveryError::UnsafeZipEntry(entry) if entry == "../escape.txt"));
        assert!(!temp.path().join("escape.txt").exists());
    }

    #[test]
    fn unpack_zip_mod_rejects_backslash_entries_that_escape_cache_root() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("evil_backslash.zip");
        write_zip(&zip_path, &[(r"..\escape.txt", b"nope".as_slice())]);
        let discovery = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"));

        let error = discovery
            .unpack_zip_mod(&zip_path)
            .expect_err("zip traversal must fail");

        assert!(
            matches!(error, DiscoveryError::UnsafeZipEntry(entry) if entry == r"..\escape.txt")
        );
        assert!(!temp.path().join("escape.txt").exists());
    }

    #[test]
    fn unpack_zip_mod_rejects_rooted_absolute_entries() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("evil_absolute.zip");
        write_zip(
            &zip_path,
            &[
                ("/escape.txt", b"unix".as_slice()),
                (r"C:\escape.txt", b"windows".as_slice()),
            ],
        );
        let discovery = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"));

        let error = discovery
            .unpack_zip_mod(&zip_path)
            .expect_err("absolute zip entry must fail");

        assert!(matches!(error, DiscoveryError::UnsafeZipEntry(entry) if entry == "/escape.txt"));
        assert!(!temp.path().join("escape.txt").exists());
    }

    #[test]
    fn unpack_zip_mod_rejects_windows_drive_absolute_entries() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("evil_windows_absolute.zip");
        write_zip(&zip_path, &[(r"C:\escape.txt", b"windows".as_slice())]);
        let discovery = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"));

        let error = discovery
            .unpack_zip_mod(&zip_path)
            .expect_err("absolute zip entry must fail");

        assert!(
            matches!(error, DiscoveryError::UnsafeZipEntry(entry) if entry == r"C:\escape.txt")
        );
        assert!(!temp.path().join("escape.txt").exists());
    }

    #[test]
    fn discovery_does_not_treat_project_zip_assets_as_mod_packages() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        let project = mods.join("project_mod");
        let asset_dir = project.join("assets");
        fs::create_dir_all(&asset_dir).expect("asset dir");
        fs::write(
            project.join("mod.toml"),
            "id = \"project_mod\"\nentry = \"main.ts\"\n",
        )
        .expect("manifest");
        fs::write(
            project.join("main.ts"),
            "export function ok() { return true; }\n",
        )
        .expect("ts");
        let asset_zip = asset_dir.join("payloads.zip");
        write_zip(
            &asset_zip,
            &[(
                "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
                b"payload".as_slice(),
            )],
        );

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("discover");

        assert_eq!(
            output
                .mods
                .iter()
                .map(DiscoveredMod::id)
                .collect::<Vec<_>>(),
            vec!["project_mod"]
        );
        assert!(
            !temp
                .path()
                .join("cache")
                .join("discovery")
                .join("project_mod__assets__payloads")
                .exists()
        );
        assert_zip_missing(
            &asset_zip,
            ".ltsdk-generated/legacy_project_mod__assets__payloads.ts",
        );
    }
    #[test]
    fn discovery_keeps_same_named_legacy_zips_as_archive_roots() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(mods.join("a")).expect("mods a dir");
        fs::create_dir_all(mods.join("b")).expect("mods b dir");
        let first_zip = mods.join("a").join("skin.zip");
        let second_zip = mods.join("b").join("skin.zip");
        write_zip(
            &first_zip,
            &[(
                "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
                b"linlin".as_slice(),
            )],
        );
        write_zip(
            &second_zip,
            &[(
                "CharacterEditor/MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t",
                b"newgate".as_slice(),
            )],
        );

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("discover");

        assert_eq!(
            output
                .mods
                .iter()
                .map(DiscoveredMod::id)
                .collect::<Vec<_>>(),
            vec!["legacy_a__skin", "legacy_b__skin"]
        );
        assert!(output.payload_archives.contains(&first_zip));
        assert!(output.payload_archives.contains(&second_zip));
        assert!(
            !temp
                .path()
                .join("cache")
                .join("discovery")
                .join("a__skin")
                .exists()
        );
        assert!(
            !temp
                .path()
                .join("cache")
                .join("discovery")
                .join("b__skin")
                .exists()
        );
        assert_zip_entry_text_contains(
            &first_zip,
            ".ltsdk-generated/legacy_a__skin.ts",
            "zip:a/skin.zip!CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
        );
        assert_zip_entry_text_contains(
            &second_zip,
            ".ltsdk-generated/legacy_b__skin.ts",
            "zip:b/skin.zip!CharacterEditor/MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t",
        );
    }
    #[test]
    fn discovery_rewrites_invalid_generated_ts_entry() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("legacy.zip");
        write_zip(
            &zip_path,
            &[
                (
                    "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
                    b"abc".as_slice(),
                ),
                (".ltsdk-generated/legacy_legacy.ts", &[0xff, 0xfe][..]),
            ],
        );

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("discover should replace invalid generated ts");

        assert_eq!(output.mods.len(), 1);
        assert_zip_entry_text_contains(
            &zip_path,
            ".ltsdk-generated/legacy_legacy.ts",
            "Generated by LTSDK-2.0",
        );
    }
    #[test]
    fn repack_zip_with_generated_ts_preserves_original_entries_without_prior_unpack() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("legacy.zip");
        write_zip(
            &zip_path,
            &[
                (
                    "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
                    b"abc".as_slice(),
                ),
                ("readme.txt", b"keep me".as_slice()),
                ("payloads/extra.zip", b"payload zip".as_slice()),
            ],
        );

        let rewritten = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .repack_zip_with_generated_ts(&zip_path, "legacy_manual", "export {};")
            .expect("repack zip");

        assert_eq!(rewritten, zip_path);
        assert_zip_entry_eq(
            &zip_path,
            "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
            b"abc",
        );
        assert_zip_entry_eq(&zip_path, "readme.txt", b"keep me");
        assert_zip_entry_eq(&zip_path, "payloads/extra.zip", b"payload zip");
        assert_zip_contains(&zip_path, ".ltsdk-generated/legacy_manual.ts");
        assert_no_repacked_zip_cache(temp.path(), "legacy.zip");
        assert_no_repacked_zip_cache(temp.path(), "legacy.ltsdk.zip");
        assert_cached_payload_zip_exists(temp.path(), "legacy", "payloads/extra.zip");
        assert_no_package_zip_copies_in_discovery_cache(temp.path());
    }
    #[test]
    fn discovery_unpacks_zip_and_rewrites_original_with_generated_ts() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("legacy.zip");
        write_zip(
            &zip_path,
            &[(
                "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
                b"abc".as_slice(),
            )],
        );

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("discover");
        assert_eq!(output.mods.len(), 1);
        assert!(output.payload_archives.contains(&zip_path));
        assert!(
            !temp
                .path()
                .join("cache")
                .join("discovery")
                .join("legacy")
                .exists()
        );
        assert_zip_contains(&zip_path, ".ltsdk-generated/legacy_legacy.ts");
        assert_no_repacked_zip_cache(temp.path(), "legacy.zip");
        assert_no_repacked_zip_cache(temp.path(), "legacy.ltsdk.zip");
        assert_no_package_zip_copies_in_discovery_cache(temp.path());

        let first_modified = zip_path
            .metadata()
            .expect("zip metadata")
            .modified()
            .expect("mtime");
        std::thread::sleep(std::time::Duration::from_millis(25));
        let second_output =
            ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
                .discover()
                .expect("rediscover");
        let second_modified = zip_path
            .metadata()
            .expect("zip metadata")
            .modified()
            .expect("mtime");

        assert_eq!(second_output.mods.len(), 1);
        assert_eq!(first_modified, second_modified);
        assert!(!mods.join("legacy.zip.ltsdk-tmp").exists());
    }
    #[test]
    fn discovery_generates_legacy_ts_for_hash_named_zip_files_without_cache_payload_copy() {
        let temp = tempdir().expect("temp dir");
        let mods = temp.path().join("mods");
        fs::create_dir_all(&mods).expect("mods dir");
        let zip_path = mods.join("green_gura.zip");
        write_zip(
            &zip_path,
            &[("RRPreview/0x26bc2a3d.g1t", b"abc".as_slice())],
        );

        let output = ModDiscovery::new(temp.path(), temp.path().join("cache").join("discovery"))
            .discover()
            .expect("discover");

        assert_eq!(output.mods.len(), 1);
        assert_eq!(output.mods[0].id(), "legacy_green_gura");
        assert!(output.payload_archives.contains(&zip_path));
        assert_zip_entry_text_contains(
            &zip_path,
            ".ltsdk-generated/legacy_green_gura.ts",
            "CE1_MPR_CGEffect_Effect_Bound_crack_07_kidsalb.g1t",
        );
        assert_zip_entry_text_contains(
            &zip_path,
            ".ltsdk-generated/legacy_green_gura.ts",
            "zip:green_gura.zip!RRPreview/0x26bc2a3d.g1t",
        );
        assert!(
            !temp
                .path()
                .join("cache")
                .join("discovery")
                .join("green_gura")
                .exists()
        );
        assert_no_package_zip_copies_in_discovery_cache(temp.path());
    }

    fn assert_no_repacked_zip_cache(root: &Path, file_name: &str) {
        let cached_zip = root.join("cache").join("discovery").join(file_name);
        assert!(
            !cached_zip.exists(),
            "discovery must rewrite the original zip, not cache {}",
            cached_zip.display()
        );
    }

    fn assert_no_package_zip_copies_in_discovery_cache(root: &Path) {
        let cache_root = root.join("cache").join("discovery");
        let Ok(entries) = fs::read_dir(&cache_root) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            assert!(
                !path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("zip")),
                "discovery cache must not keep package zip copies: {}",
                path.display()
            );
        }
    }

    fn assert_cached_payload_zip_exists(root: &Path, zip_stem: &str, relative_path: &str) {
        let payload_zip = root
            .join("cache")
            .join("discovery")
            .join(zip_stem)
            .join(relative_path);
        assert!(
            payload_zip.is_file(),
            "discovery cache should keep unpacked payload zip files: {}",
            payload_zip.display()
        );
    }

    fn assert_zip_contains(path: &Path, expected: &str) {
        let file = File::open(path).expect("zip file");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        assert!(archive.by_name(expected).is_ok(), "missing {expected}");
    }

    fn assert_zip_entry_eq(path: &Path, expected: &str, expected_bytes: &[u8]) {
        let file = File::open(path).expect("zip file");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        let mut entry = archive
            .by_name(expected)
            .unwrap_or_else(|_| panic!("missing {expected}"));
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes).expect("read zip entry");
        assert_eq!(bytes, expected_bytes);
    }

    fn assert_zip_entry_text_contains(path: &Path, expected: &str, needle: &str) {
        let file = File::open(path).expect("zip file");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        let mut entry = archive
            .by_name(expected)
            .unwrap_or_else(|_| panic!("missing {expected}"));
        let mut text = String::new();
        entry
            .read_to_string(&mut text)
            .expect("read zip entry text");
        assert!(
            text.contains(needle),
            "{expected} does not contain {needle}"
        );
    }

    fn assert_zip_missing(path: &Path, expected: &str) {
        let file = File::open(path).expect("zip file");
        let mut archive = zip::ZipArchive::new(file).expect("zip archive");
        assert!(archive.by_name(expected).is_err(), "unexpected {expected}");
    }

    fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
        let file = File::create(path).expect("zip file");
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, bytes) in entries {
            writer.start_file(*name, options).expect("start file");
            writer.write_all(bytes).expect("write bytes");
        }
        writer.finish().expect("finish zip");
    }
}
