use ltsdk::{LtsdkRuntime, LtsdkRuntimeOptions, nightly::NightlyFeatures};
use std::env;
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let dist_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("dist"));
    let exe_dir = env::current_exe()?
        .parent()
        .ok_or("current executable has no parent")?
        .to_path_buf();
    let source_dll = exe_dir.join("ltsdk.dll");
    let source_pdb = exe_dir.join("ltsdk.pdb");

    prepare_dist_dir(&dist_dir)?;
    copy_file(
        &source_dll,
        &dist_dir.join("plugins").join("sdk").join("sdk.dll"),
    )?;
    if source_pdb.is_file() {
        copy_file(
            &source_pdb,
            &dist_dir.join("plugins").join("sdk").join("sdk.pdb"),
        )?;
    }
    let sdk_dir = dist_dir.join("plugins").join("sdk");
    write_sdk_plugin_manifest(&sdk_dir.join("plugin.toml"))?;
    copy_dir(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("oppw4-data"),
        &sdk_dir.join("oppw4-data"),
    )?;

    let generated_dir = dist_dir.join("generated");
    let runtime = LtsdkRuntime::new(
        LtsdkRuntimeOptions::new(dist_dir.join(".ltsdk-cache"))
            .with_nightly_features(NightlyFeatures::all_enabled()),
    )?;
    runtime.write_sdk_files(&generated_dir)?;
    runtime.shutdown()?;

    let examples_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("typescript");
    copy_dir(
        &examples_dir.join("whitebeard_moveset"),
        &dist_dir.join("mods").join("whitebeard_moveset"),
    )?;
    copy_dir(
        &examples_dir.join("aura_zoro"),
        &dist_dir.join("mods").join("aura_zoro"),
    )?;
    copy_dir(
        &examples_dir.join("fx_rgba_color"),
        &dist_dir.join("mods").join("fx_rgba_color"),
    )?;

    println!("packaged LTSDK-2.0 to {}", dist_dir.display());
    Ok(())
}

fn prepare_dist_dir(dist_dir: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(dist_dir)?;
    remove_dir_if_exists(&dist_dir.join("plugins").join("sdk"))?;
    remove_dir_if_exists(&dist_dir.join("generated"))?;
    remove_dir_if_exists(&dist_dir.join("mods"))?;
    remove_file_if_exists(&dist_dir.join("sdk.dll"))?;
    remove_file_if_exists(&dist_dir.join("sdk.pdb"))?;
    Ok(())
}

fn write_sdk_plugin_manifest(destination: &Path) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(
        destination,
        "[plugin]\nid = \"sdk.core\"\nversion = \"0.1.0\"\nentry = \"sdk.dll\"\n\n[capabilities]\nprovides = [\"sdk.core\"]\n",
    )?;
    Ok(())
}

fn remove_dir_if_exists(path: &Path) -> Result<(), Box<dyn Error>> {
    if path.exists() {
        fs::remove_dir_all(path)?;
    }
    Ok(())
}

fn remove_file_if_exists(path: &Path) -> Result<(), Box<dyn Error>> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, destination)?;
    Ok(())
}

fn copy_dir(source: &Path, destination: &Path) -> Result<(), Box<dyn Error>> {
    fs::create_dir_all(destination)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir(&source_path, &destination_path)?;
        } else if file_type.is_file() {
            copy_file(&source_path, &destination_path)?;
        }
    }
    Ok(())
}
