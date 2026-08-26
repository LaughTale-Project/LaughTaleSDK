# Nightly Rust Features Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add Rust-only nightly feature gates that create disabled-by-default SDK configuration and prevent disabled contracts, hooks, workers, preludes, and event polling from running.

**Architecture:** A proc-macro attaches a validated feature name to each experimental contract through a `NightlyContract` trait. `NightlyFeatures` owns TOML reconciliation and is passed into RustTS contract registration, script prelude construction, and OPPW4 native startup so every layer consults the same immutable startup snapshot.

**Tech Stack:** Rust 1.96, edition 2024, proc-macro2, quote, syn 2, serde, toml 0.9, RustTS 0.1.0, tempfile.

## Global Constraints

- Initial feature names are exactly `fx`, `mission`, `difficulty`, `rank`, `rewards`, and `overlay`.
- Persist keys as `<feature>_enable` under `[nightly]`; every missing key defaults to `false`.
- Preserve existing boolean values and unrelated TOML data.
- Treat malformed TOML, invalid `[nightly]`, invalid switch types, and write failures as fatal initialization errors.
- Read configuration once; live reload and hook removal are out of scope.
- Filtering is implemented in Rust. There is no TypeScript-side flag or wrapper guard.
- SDK generation explicitly enables all nightly contracts.
- No disabled feature may start a hook, scan, worker, prelude, or polling/emission path.
- Existing signature verification remains mandatory before memory patches.

---

### Task 1: Attribute macro and configuration model

**Files:**
- Create: `ltsdk-macros/Cargo.toml`
- Create: `ltsdk-macros/src/lib.rs`
- Create: `src/nightly.rs`
- Modify: `Cargo.toml`
- Modify: `src/lib.rs`
- Test: `src/nightly.rs`

**Interfaces:**
- Produces: `#[nightly(feature = "name")]`, `NightlyContract::NIGHTLY_FEATURE`, `NightlyFeatures::{all_disabled, all_enabled, enabled, load_or_create}`, and `NightlyConfigError`.
- Consumes: `toml::Value`, `std::fs`, and the six exact feature names from the global constraints.

- [ ] **Step 1: Add failing configuration and metadata tests**

```rust
#[nightly(feature = "mission")]
struct ExampleNightlyContract;

#[test]
fn attribute_exposes_the_declared_feature() {
    assert_eq!(ExampleNightlyContract::NIGHTLY_FEATURE, "mission");
}

#[test]
fn load_or_create_adds_false_defaults_and_preserves_other_values() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "title = \"keep\"\n[nightly]\nmission_enable = true\n").unwrap();
    let features = NightlyFeatures::load_or_create(&path).unwrap();
    let rewritten = std::fs::read_to_string(path).unwrap();
    assert!(features.enabled("mission"));
    assert!(!features.enabled("fx"));
    assert!(rewritten.contains("title = \"keep\""));
    assert!(rewritten.contains("fx_enable = false"));
}

#[test]
fn rejects_non_boolean_switches() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("config.toml");
    std::fs::write(&path, "[nightly]\nfx_enable = \"yes\"\n").unwrap();
    assert!(NightlyFeatures::load_or_create(path).unwrap_err().to_string().contains("fx_enable"));
}
```

- [ ] **Step 2: Run the focused tests and confirm RED**

Run: `cargo test nightly::tests --lib`

Expected: compilation fails because the macro, trait, and configuration types do not exist.

- [ ] **Step 3: Implement the proc-macro and immutable feature snapshot**

```rust
// ltsdk-macros/src/lib.rs
#[proc_macro_attribute]
pub fn nightly(args: TokenStream, item: TokenStream) -> TokenStream {
    // Parse exactly `feature = "ascii_snake_case"`, reject other forms,
    // preserve the struct, and emit the NightlyContract implementation.
}

// src/nightly.rs
pub const KNOWN_NIGHTLY_FEATURES: [&str; 6] =
    ["fx", "mission", "difficulty", "rank", "rewards", "overlay"];

pub trait NightlyContract {
    const NIGHTLY_FEATURE: &'static str;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NightlyFeatures {
    enabled: std::collections::BTreeSet<String>,
}

impl NightlyFeatures {
    pub fn all_disabled() -> Self;
    pub fn all_enabled() -> Self;
    pub fn enabled(&self, feature: &str) -> bool;
    pub fn load_or_create(path: impl AsRef<std::path::Path>) -> Result<Self, NightlyConfigError>;
}
```

Reconciliation parses to `toml::Value`, validates the existing `nightly` table, inserts only absent keys, writes only when defaults were added, and creates the parent directory before the first file write.

- [ ] **Step 4: Run focused tests and confirm GREEN**

Run: `cargo test nightly::tests --lib`

Expected: all nightly module tests pass.

- [ ] **Step 5: Commit the configuration foundation**

```powershell
git add Cargo.toml Cargo.lock ltsdk-macros src/nightly.rs src/lib.rs
git commit -m "feat: add nightly feature configuration"
```

### Task 2: Annotated contract registration and conditional preludes

**Files:**
- Modify: `src/contracts/fx.rs`
- Modify: `src/contracts/mission.rs`
- Modify: `src/contracts/difficulty.rs`
- Modify: `src/contracts/rank.rs`
- Modify: `src/contracts/rewards.rs`
- Modify: `src/contracts/overlay.rs`
- Modify: `src/contracts/mod.rs`
- Modify: `src/runtime/mod.rs`
- Modify: `src/runtime/sdk.rs`
- Modify: `src/bin/ltsdk-generate-sdk.rs`
- Modify: `src/bin/ltsdk-package.rs`
- Test: `tests/contracts.rs`

**Interfaces:**
- Consumes: `NightlyContract` and `NightlyFeatures` from Task 1.
- Produces: `register_ltsdk_contracts(registry, &NightlyFeatures)`, `LtsdkRuntimeOptions::with_nightly_features`, and feature-aware `with_mod_prelude`.

- [ ] **Step 1: Add failing registry, runtime, and generator tests**

```rust
#[test]
fn disabled_nightly_contracts_are_absent_from_generated_sdk() {
    let runtime = LtsdkRuntime::new(
        LtsdkRuntimeOptions::new(tempfile::tempdir().unwrap().path().join("cache"))
            .with_nightly_features(NightlyFeatures::all_disabled()),
    ).unwrap();
    let output = tempfile::tempdir().unwrap();
    runtime.write_sdk_files(output.path()).unwrap();
    let declarations = std::fs::read_to_string(output.path().join("rustts.d.ts")).unwrap();
    assert!(!declarations.contains("namespace fx"));
    assert!(!declarations.contains("namespace mission"));
}

#[test]
fn enabled_nightly_contracts_are_registered() {
    let runtime = runtime_with_features(NightlyFeatures::all_enabled());
    let declarations = write_declarations(&runtime);
    assert!(declarations.contains("namespace fx"));
    assert!(declarations.contains("namespace mission"));
}
```

Add a script-load regression test proving a stable `character.find` mod loads with all nightly groups disabled; this catches unconditional imports from `RANK_PRELUDE`, `FX_PRELUDE`, or `overlay_prelude`.

- [ ] **Step 2: Run the focused integration tests and confirm RED**

Run: `cargo test --test contracts disabled_nightly_contracts_are_absent_from_generated_sdk`

Expected: compilation fails because runtime options cannot receive nightly features.

- [ ] **Step 3: Annotate every experimental contract and gate typed registration**

```rust
#[nightly(feature = "fx")]
pub struct FxAdd;

fn register_nightly_function<C>(
    registry: &InMemoryHostContractRegistry,
    features: &NightlyFeatures,
) -> Result<(), VmError>
where
    C: HostFunction + NightlyContract,
{
    if features.enabled(C::NIGHTLY_FEATURE) {
        registry.typed_function::<C>()?;
    }
    Ok(())
}
```

Provide the equivalent callback helper, keep stable registrations unconditional, and assign every contract to exactly one of the six groups.

- [ ] **Step 4: Thread the snapshot through runtime construction and prelude assembly**

```rust
pub struct LtsdkRuntimeOptions {
    pub nightly_features: NightlyFeatures,
    // existing fields remain
}

pub fn with_nightly_features(mut self, features: NightlyFeatures) -> Self {
    self.nightly_features = features;
    self
}
```

Store the snapshot on `LtsdkRuntime`. Build rank, FX, and overlay preludes only when their corresponding features are enabled. Update both SDK binaries to pass `NightlyFeatures::all_enabled()` explicitly so release declarations retain experimental APIs.

- [ ] **Step 5: Run all contract tests and confirm GREEN**

Run: `cargo test --test contracts`

Expected: existing tests plus enabled/disabled registry and prelude tests pass.

- [ ] **Step 6: Commit contract gating**

```powershell
git add src/contracts src/runtime src/bin tests/contracts.rs
git commit -m "feat: gate experimental Rust contracts"
```

### Task 3: Gate hooks, backends, workers, and event polling

**Files:**
- Modify: `src/ffi.rs`
- Modify: `src/result.rs`
- Modify: `src/rewards.rs`
- Modify: `src/overlay/mod.rs`
- Test: `src/ffi.rs`

**Interfaces:**
- Consumes: the immutable `NightlyFeatures` snapshot from Task 1 and the runtime option from Task 2.
- Produces: `initialize_nightly_integrations(&NightlyFeatures)`, feature-aware `start_oppw4_runtime_boot`, `initialize_ltsdk_runtime`, and `event_pump`.

- [ ] **Step 1: Add failing pure startup-plan and FFI configuration tests**

```rust
#[test]
fn disabled_startup_plan_installs_no_nightly_integrations() {
    let plan = NightlyStartupPlan::from_features(&NightlyFeatures::all_disabled());
    assert!(!plan.install_result_hook);
    assert!(!plan.install_rewards_hook);
    assert!(!plan.start_overlay_backend);
}

#[test]
fn oppw4_initialize_creates_sdk_config_before_runtime_boot() {
    // Initialize with a temporary plugin_root, wait for boot, shut down,
    // and assert plugin_root/config.toml contains all six false switches.
}
```

Add feature-specific event-plan assertions for `poll_mission`, `poll_difficulty`, `poll_rank`, `poll_rewards`, and `poll_overlay` so gating is tested without installing real Windows hooks.

- [ ] **Step 2: Run focused FFI tests and confirm RED**

Run: `cargo test ffi::tests::disabled_startup_plan_installs_no_nightly_integrations --lib`

Expected: compilation fails because `NightlyStartupPlan` does not exist.

- [ ] **Step 3: Load configuration before native experimental startup**

```rust
let plugin_root = string_from_c(init.plugin_root_utf8).map(PathBuf::from);
let nightly = match plugin_root
    .as_ref()
    .map(|root| NightlyFeatures::load_or_create(root.join("config.toml")))
    .transpose()
{
    Ok(Some(features)) => features,
    Ok(None) => NightlyFeatures::all_disabled(),
    Err(error) => {
        diagnostics::error("nightly", error.to_string());
        return LTSDK_ERR_CONFIG;
    }
};
```

Pass `nightly.clone()` to runtime boot. Invoke result hooks only for `rank`, reward hooks only for `rewards`, and overlay debug/backend startup only for `overlay`. Keep `active_character::start()` enabled because stable player contracts depend on it.

- [ ] **Step 4: Gate event-pump work with the same snapshot**

Pass `NightlyFeatures` into `event_pump`. Skip overlay drain/update, mission refresh and callbacks, difficulty callbacks, result drain/rank callbacks, and reward drain/callbacks according to their exact switches. Preserve stable game tick and player-character activity.

Emit one summary line per known feature after configuration is resolved. Disabled features log `contracts=skipped runtime=skipped`; installation failures remain warnings/errors from the installer and are not reported as ordinary disabled states.

- [ ] **Step 5: Run library and FFI tests and confirm GREEN**

Run: `cargo test --lib`

Expected: configuration, startup-plan, FFI lifecycle, and existing library tests pass without touching live game memory.

- [ ] **Step 6: Commit native lifecycle gating**

```powershell
git add src/ffi.rs src/result.rs src/rewards.rs src/overlay/mod.rs
git commit -m "feat: skip disabled nightly hooks and workers"
```

### Task 4: Documentation and release verification

**Files:**
- Modify: `README.md`
- Modify: `docs/DEVELOPMENT.md`
- Modify: `docs/ARCHITECTURE.md`
- Modify: `docs/MODDING.md`

**Interfaces:**
- Consumes: the final configuration keys and restart semantics from Tasks 1-3.
- Produces: user-facing enablement and release instructions.

- [ ] **Step 1: Document the default-disabled configuration**

Add this exact example and state that changes require a game restart:

```toml
[nightly]
fx_enable = false
mission_enable = false
difficulty_enable = false
rank_enable = false
rewards_enable = false
overlay_enable = false
```

Explain that disabled groups do not register Rust contracts or install their native runtime integrations, while the generated SDK declarations still document available experimental APIs.

- [ ] **Step 2: Verify formatting and the complete test suite**

Run: `cargo fmt --check`

Expected: exit code 0.

Run: `cargo test`

Expected: exit code 0 with zero failed tests.

- [ ] **Step 3: Verify Clippy and SDK generation**

Run: `cargo clippy --all-targets -- -D warnings`

Expected: exit code 0 with no warnings.

Run: `cargo run --bin ltsdk-generate-sdk -- generated`

Expected: exit code 0 and generated declarations containing the enabled nightly namespaces.

- [ ] **Step 4: Inspect the final diff and commit documentation**

Run: `git diff --check`

Expected: exit code 0 with no whitespace errors.

```powershell
git add README.md docs/DEVELOPMENT.md docs/ARCHITECTURE.md docs/MODDING.md
git commit -m "docs: explain nightly feature switches"
```
