use ltsdk::{LtsdkRuntime, LtsdkRuntimeOptions, nightly::NightlyFeatures};
use std::env;
use std::error::Error;
use std::path::PathBuf;

fn main() -> Result<(), Box<dyn Error>> {
    let output_dir = env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("generated"));
    let cache_dir = env::temp_dir().join("ltsdk-2.0-sdk-cache");
    let runtime = LtsdkRuntime::new(
        LtsdkRuntimeOptions::new(cache_dir).with_nightly_features(NightlyFeatures::all_enabled()),
    )?;

    runtime.write_sdk_files(&output_dir)?;
    runtime.shutdown()?;

    println!("wrote LTSDK TypeScript SDK to {}", output_dir.display());
    Ok(())
}
