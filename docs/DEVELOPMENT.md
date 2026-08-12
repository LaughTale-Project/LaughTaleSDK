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

It generates data, runs formatting, Clippy and tests, builds the release DLL, and smoke-tests
the packaged output. The package command intentionally includes only the Whitebeard
moveset smoke mod; it does not install incomplete examples into a game directory.

## Release checklist

1. Run formatting, tests, and Clippy.
2. Run the package script without `-SkipTests` or `-SkipSmoke`.
3. Test the package in a clean game copy with the target loader.
4. Check `ltsdk2.log` for startup, mod-discovery, and provider errors.
5. Document the tested game build and loader version with the release artifact.
6. Run `cargo audit` (or confirm that the dependency-audit CI job passed).

## Supported platform and compatibility

LTSDK targets **Windows x64 only**. Every release must be validated in-game with the
game build and loader version recorded in the release notes. Features that install a
memory hook first rescan and reread their signature immediately before patching; if
that validation fails, the feature is disabled and the reason is written to `ltsdk2.log`.

The loader ABI is currently version `2`. A compatible loader must populate
`LoaderSdkInit.struct_size` with the full byte size of its C-compatible structure; the DLL
rejects older or truncated structures before it reads optional loader callbacks.

## Repository conventions

- `src/` contains the DLL, runtime, contracts, and game integration.
- `examples/typescript/` contains user-facing mod templates.
- `oppw4-data/` contains generated metadata and extracted vanilla movesets.
- `oppw4-data/tools/linkdata_dumper/` is a standalone Rust tool for LINKDATA payloads.
- Build output belongs in ignored `dist/`, `generated/`, and `target/` directories.

## Experimental Rust features

Apply `#[nightly(feature = "snake_case_name")]` to every experimental contract in a group.
The macro automatically contributes that name to the generated `[nightly]` configuration.
Use the same feature name when gating its native initializer and event work; do not install a
hook and then reject calls later.

All new switches default to `false`. Existing boolean values and unrelated TOML data are
preserved when missing switches are added. Invalid TOML or non-boolean nightly values abort
initialization before experimental hooks start. Configuration is read once, so validation in
game must include a full restart after changing a switch.
