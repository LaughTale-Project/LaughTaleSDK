# Development and release

## Local checks

Run these commands from the repository root:

```powershell
cargo fmt --check
cargo test
cargo clippy --all-targets -- -D warnings
```

The repository pins Rust `1.96` in `rust-toolchain.toml`.

## Build a release package

Use the PowerShell script for a repeatable package:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1
```

It performs four steps: generate data, run tests, build the release DLL, and smoke-test
the packaged output. The package command intentionally includes only the Whitebeard
moveset smoke mod; it does not install incomplete examples into a game directory.

## Release checklist

1. Run formatting, tests, and Clippy.
2. Run the package script without `-SkipTests` or `-SkipSmoke`.
3. Test the package in a clean game copy with the target loader.
4. Check `ltsdk2.log` for startup, mod-discovery, and provider errors.
5. Document the tested game build and loader version with the release artifact.

## Repository conventions

- `src/` contains the DLL, runtime, contracts, and game integration.
- `examples/typescript/` contains user-facing mod templates.
- `oppw4-data/` contains generated metadata and extracted vanilla movesets.
- `oppw4-data/tools/linkdata_dumper/` is a standalone Rust tool for LINKDATA payloads.
- Build output belongs in ignored `dist/`, `generated/`, and `target/` directories.
