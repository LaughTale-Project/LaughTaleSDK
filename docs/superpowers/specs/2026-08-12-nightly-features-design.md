# Nightly Rust Features Design

## Goal

Allow experimental LTSDK Rust contracts to be released in the normal DLL while remaining disabled by default. A single Rust `#[nightly(feature = "...")]` declaration identifies the feature, and the SDK's `config.toml` controls whether the feature's contracts, hooks, workers, and event activity run.

## Scope

The first nightly feature groups are:

- `fx`
- `mission`
- `difficulty`
- `rank`
- `rewards`
- `overlay`

Every group defaults to disabled. Stable contracts remain registered and behave exactly as before.

This mechanism filters Rust initialization and execution. It does not add a separate TypeScript filtering layer. Generated TypeScript output continues to reflect the Rust contract registry it is generated from.

## Rust Attribute and Metadata

Add a small proc-macro crate to the workspace that exports:

```rust
#[nightly(feature = "mission")]
pub struct MissionStart;
```

The attribute preserves the annotated item and emits metadata implementing a shared LTSDK nightly-contract trait. The feature argument is required so several contracts and their hooks can share one configuration switch. Feature names must be non-empty ASCII snake_case identifiers.

Annotated contracts are still compiled into the DLL. The attribute controls their participation in runtime registration; it is not conditional compilation.

## Configuration

The OPPW4 initializer resolves the SDK configuration path as `<plugin_root>/config.toml`. If no plugin root is supplied, configuration is held in memory with all nightly features disabled and no file is written.

At startup, LTSDK reads the existing TOML document and reconciles the `[nightly]` table with all known annotated feature groups. Missing entries are appended as `<feature>_enable = false`. Existing boolean values and unrelated configuration are preserved.

The resulting initial table is equivalent to:

```toml
[nightly]
fx_enable = false
mission_enable = false
difficulty_enable = false
rank_enable = false
rewards_enable = false
overlay_enable = false
```

Malformed TOML, a non-table `nightly` value, or a non-boolean nightly switch is a configuration error. OPPW4 initialization must fail before contracts or hooks are installed, and diagnostics must identify the path and invalid key. Failure to write a required new/default entry is also fatal for initialization.

Configuration is read once during SDK initialization. Changing the file requires restarting the game; live reload is out of scope.

## Runtime Registration

`register_ltsdk_contracts` receives the resolved nightly configuration. Stable contracts use the existing unconditional registry chain. Each annotated contract goes through typed helper functions that inspect its generated nightly metadata before calling `typed_function` or `typed_callback`.

When a group is disabled, none of its contracts are registered in RustTS. When enabled, all contracts assigned to that group are registered normally.

The initial grouping follows the public feature areas:

- `fx`: all `fx.*` contracts.
- `mission`: mission state and mission start/end callbacks.
- `difficulty`: current difficulty and difficulty-change callback.
- `rank`: custom rank-counter contracts and the rank-result callback.
- `rewards`: reward callback contracts.
- `overlay`: overlay tab/action contracts.

## Hook and Worker Lifecycle

Replace unconditional feature startup in `ltsdk_oppw4_initialize` with a central nightly startup phase driven by the same resolved configuration used for contract registration.

Each feature owns a focused initializer which may install hooks, start workers, or enable backends. Disabled initializers are never called. This includes direct hook installation, delayed installation threads, active polling, callback emission, and feature-specific maintenance workers.

The first mapping is:

- `fx`: the contracts, FX compatibility prelude, and lazy FX install worker are available only when FX is enabled.
- `mission`: mission polling/emission in the event pump runs only when mission is enabled.
- `difficulty`: difficulty polling/emission runs only when difficulty is enabled.
- `rank`: rank compatibility prelude, rank hook installation, and rank polling/emission run only when rank is enabled.
- `rewards`: reward hooks and reward polling/emission run only when rewards is enabled.
- `overlay`: debug enablement, backend hooks, overlay action polling/emission, and overlay compatibility prelude run only when overlay is enabled.

Shared infrastructure may continue running when required by a stable feature, but a disabled nightly group must not be the reason a hook, thread, scan, or poll starts. Where one native hook supplies more than one group, it is installed if at least one dependent enabled group requires it, and emissions remain gated per group.

## Diagnostics

Nightly startup logs once per feature group at informational level:

```text
nightly feature=mission enabled contracts=registered runtime=started
nightly feature=mission disabled contracts=skipped runtime=skipped
```

Individual hook installers retain warnings and errors for real installation failures. They no longer report a disabled feature as an unavailable or failed hook. Detailed hook-address logs remain available only after the feature has been enabled and installation attempted.

Configuration reconciliation logs the resolved path and whether defaults were added, without rewriting or logging unrelated configuration values.

## SDK Generation

Normal runtime registration honors `config.toml`. The standalone SDK generator uses an explicit generation configuration with every known nightly feature enabled so released declarations continue to document compile-time-available experimental APIs. This is still driven by the Rust registry rather than by post-processing TypeScript symbols.

## Errors and Safety

- No experimental hook is installed before configuration validation succeeds.
- A disabled group cannot be reached through RustTS because its contracts are absent from the runtime registry.
- Hook initialization remains idempotent under the existing `OnceLock`/state mechanisms.
- Existing signature verification rules remain mandatory before every memory patch.
- Shutdown keeps its current behavior; adding dynamic hook removal is out of scope because nightly values cannot change during a process.

## Testing

Tests cover:

- parsing an existing `[nightly]` table;
- creating all missing switches with `false` defaults while preserving unrelated TOML;
- preserving explicit `true` and `false` values;
- rejecting invalid tables and switch types;
- deriving contract metadata from `#[nightly(feature = "...")]`;
- excluding disabled functions and callbacks from a real RustTS registry;
- registering enabled functions and callbacks;
- proving disabled feature initializers are not invoked;
- proving enabled feature initializers are invoked once;
- generating SDK declarations with all nightly contracts enabled;
- FFI initialization creating `<plugin_root>/config.toml` before any nightly startup.

The full Rust formatting, unit/integration test, Clippy, and SDK generation checks remain required.

## Out of Scope

- TypeScript-side feature flags or wrapper guards.
- Runtime configuration reload.
- Removing hooks after they have been installed.
- Per-mod nightly preferences.
- Automatically promoting a nightly feature to stable.
