# FX `setRGBAColor` Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an experimental `fx.setRGBAColor`/`fx.clearRGBAColor` API, a safe native aura-color probe on the existing update detour, and an interactive TypeScript example mod.

**Architecture:** Keep the public contracts in `contracts/fx.rs`, isolate RGBA validation/state/filtering in a new `fx/color.rs`, and let `fx/detour.rs` provide only validated observations from the existing aura update hook. The first build arms and diagnoses a local-player/effect-ID request but never writes an unconfirmed RGBA offset; actual mutation is enabled only through a named validated layout.

**Tech Stack:** Rust 2024, RustTS typed contracts, serde/TsSchema, Windows x64 inline hook already used by LTSDK, TypeScript example mods, Cargo tests and Clippy.

## Global Constraints

- The exported names are exactly `fx.setRGBAColor` and `fx.clearRGBAColor`.
- The contracts use the existing `#[nightly(feature = "fx")]` gate.
- The initial target is exactly `"localPlayer"`; other values return a normal contract rejection.
- RGBA channels are finite `f32` values clamped to `0.0..=1.0`.
- No DirectX hook is added in this prototype.
- No memory write occurs without a named layout validated for the supported executable.
- Cargo compilation uses its default parallelism; serial test execution is used only if a test demonstrably races on global hook state.

---

### Task 1: RGBA request model and pure filtering

**Files:**
- Create: `src/fx/color.rs`
- Modify: `src/fx/mod.rs`
- Test: `src/fx/color.rs`

**Interfaces:**
- Produces: `RgbaColor::new(r, g, b, a) -> Result<RgbaColor, String>`.
- Produces: `set_request(effect_id: u32, color: RgbaColor) -> Result<ColorApplyReport, String>` and `clear_request() -> ColorApplyReport`.
- Produces: `request() -> Option<RgbaRequest>` and `matches_request(request, observed_effect_id, observed_owner, local_player_fx_owner) -> bool` for the detour.
- Produces: `ColorApplyReport { layout: ColorLayoutStatus, applied: bool }`.

- [ ] **Step 1: Write failing validation and filter tests**

```rust
#[test]
fn clamps_finite_rgba_channels() {
    assert_eq!(RgbaColor::new(-1.0, 0.25, 2.0, 1.0).unwrap(), RgbaColor {
        r: 0.0, g: 0.25, b: 1.0, a: 1.0,
    });
}

#[test]
fn rejects_non_finite_rgba_channels() {
    assert!(RgbaColor::new(f32::NAN, 0.0, 0.0, 1.0).is_err());
}

#[test]
fn request_matches_only_effect_and_local_owner() {
    let request = RgbaRequest { effect_id: 2830, color: RgbaColor::WHITE };
    assert!(matches_request(&request, 2830, 0x1234, 0x1234));
    assert!(!matches_request(&request, 42, 0x1234, 0x1234));
    assert!(!matches_request(&request, 2830, 0x5678, 0x1234));
    assert!(!matches_request(&request, 2830, 0, 0));
}
```

- [ ] **Step 2: Verify RED**

Run: `cargo test fx::color::tests`

Expected: compilation fails because `fx::color` and its types do not exist.

- [ ] **Step 3: Implement the focused state module**

Create copyable `RgbaColor`, `RgbaRequest`, and `ColorLayoutStatus` types. Store the optional request in `OnceLock<RwLock<Option<RgbaRequest>>>`. Clamp with `f32::clamp` only after checking all four channels with `is_finite`. Define the initial layout status as `Unvalidated` and make `set_request` retain the valid request while reporting `applied: false`; `clear_request` removes it.

Expose from `src/fx/mod.rs` only the types/functions needed by contracts, while keeping detour helpers `pub(super)`.

- [ ] **Step 4: Verify GREEN**

Run: `cargo test fx::color::tests`

Expected: all color model tests pass.

- [ ] **Step 5: Commit**

```text
git add src/fx/mod.rs src/fx/color.rs
git commit -m "feat: add safe FX RGBA request state"
```

### Task 2: RustTS contracts and nightly registration

**Files:**
- Modify: `src/contracts/fx.rs`
- Modify: `src/contracts/mod.rs`
- Modify: `tests/contracts.rs`

**Interfaces:**
- Consumes: `fx::RgbaColor`, `fx::set_rgba_color`, and `fx::clear_rgba_color` from Task 1.
- Produces: `FxSetRGBAColor` at `fx.setRGBAColor` and `FxClearRGBAColor` at `fx.clearRGBAColor`.
- Input shape: `{ effectId: number; target: string; color: { r: number; g: number; b: number; a: number } }`.
- Output shape: `{ accepted: boolean; effectId?: number; target: string; color?: FxRGBAColor; applied: boolean; reason?: string }`.

- [ ] **Step 1: Write failing contract tests**

Add direct-call tests that assert:

```rust
let output = FxSetRGBAColor::call(serde_json::from_value(json!({
    "effectId": 2830,
    "target": "localPlayer",
    "color": { "r": -1.0, "g": 0.25, "b": 2.0, "a": 1.0 }
})).unwrap()).unwrap();
assert!(!output.accepted);
assert_eq!(output.color.unwrap().r, 0.0);
assert!(output.reason.unwrap().contains("layout"));
```

Also assert that `target: "all"` is rejected and `FxClearRGBAColor::call({})` clears the armed request. Extend the generated SDK test with exact `setRGBAColor`/`clearRGBAColor` declarations and extend the disabled-nightly test to assert both are absent.

- [ ] **Step 2: Verify RED**

Run: `cargo test --test contracts rgba_color`

Expected: compilation fails because the two contracts do not exist.

- [ ] **Step 3: Implement contracts and registration**

Define `FxRGBAColorInput`, `FxSetRGBAColorInput`, `FxSetRGBAColorOutput`, empty `FxClearRGBAColorInput`, and `FxClearRGBAColorOutput`. Validate the exact target string before arming the request. Mark both contract structs `#[nightly(feature = "fx")]`, export them from `contracts/mod.rs`, and register them beside the existing FX contracts with `nightly_function!`.

The set call reports `accepted: false`, `applied: false`, and `reason: "FX RGBA layout is not validated for this executable"` while safely retaining the request for native diagnostics. Clear reports success when the request is removed.

- [ ] **Step 4: Verify GREEN**

Run: `cargo test --test contracts rgba_color`

Expected: direct contract, generated SDK, and nightly filtering assertions pass.

- [ ] **Step 5: Commit**

```text
git add src/contracts/fx.rs src/contracts/mod.rs tests/contracts.rs
git commit -m "feat: expose nightly fx setRGBAColor contracts"
```

### Task 3: Native diagnostic observation on the existing aura detour

**Files:**
- Modify: `src/fx/color.rs`
- Modify: `src/fx/data.rs`
- Modify: `src/fx/detour.rs`
- Modify: `src/fx/install.rs`
- Test: `src/fx/color.rs`
- Test: `src/fx/detour.rs`

**Interfaces:**
- Consumes: the active `RgbaRequest` from Task 1 and existing observed `effect`, `owner`, and local FX owner pointers.
- Produces: `observe_match(effect_base: usize, request: RgbaRequest) -> ObservationOutcome` with throttled counters and bounded diagnostics.
- Produces: `apply_validated_layout(effect_base, natural, requested) -> Result<(), String>` that rejects `ColorLayoutStatus::Unvalidated` before any write.

- [ ] **Step 1: Write failing safety tests**

```rust
#[test]
fn unvalidated_layout_never_returns_a_write_target() {
    assert_eq!(rgba_address(ColorLayoutStatus::Unvalidated, 0x1000), None);
}

#[test]
fn diagnostic_logging_is_throttled() {
    let mut throttle = ObservationThrottle::default();
    assert!(throttle.should_log(1));
    assert!(!throttle.should_log(2));
    assert!(throttle.should_log(120));
}
```

Extend detour filter tests so an absent request, mismatched effect ID, mismatched owner, and zero owner all skip color observation.

- [ ] **Step 2: Verify RED**

Run: `cargo test fx::color::tests fx::detour::tests`

Expected: compilation fails because layout resolution and observation throttling do not exist.

- [ ] **Step 3: Add observation fields and safe helpers**

Append shared-data counters for RGBA matches and diagnostic snapshots; do not change existing field offsets. Implement a named `ColorLayoutStatus::Unvalidated` resolver that always returns `None`. Add bounded reads only through the host `read_memory` callback and only from the already observed effect base, recording at most a small fixed snapshot for logs. Never dereference a derived candidate directly.

In `aura_update_detour`, after the natural effect ID and owner are known, call the color filter/observer. Leave the original aura update call and existing temporary effect-ID restoration behavior unchanged. Log the first match and then every 120th match, including effect ID and observation count but not exposing pointers to TypeScript.

- [ ] **Step 4: Verify GREEN and regression coverage**

Run: `cargo test fx::color::tests fx::detour::tests`

Run: `cargo test --lib`

Expected: all unit tests pass with default Cargo parallelism.

- [ ] **Step 5: Commit**

```text
git add src/fx/color.rs src/fx/data.rs src/fx/detour.rs src/fx/install.rs
git commit -m "feat: diagnose RGBA layout from aura update hook"
```

### Task 4: Interactive TypeScript example mod

**Files:**
- Create: `examples/typescript/fx_rgba_color/mod.toml`
- Create: `examples/typescript/fx_rgba_color/main.ts`
- Modify: `tests/contracts.rs`
- Modify: `src/bin/ltsdk-package.rs`

**Interfaces:**
- Consumes: `fx.setRGBAColor`, `fx.clearRGBAColor`, and existing overlay functions.
- Produces: packaged example mod `fx_rgba_color` with effect-ID and RGBA controls.

- [ ] **Step 1: Write the failing example-loading test**

Copy the existing `fx_settings` integration-test pattern. Load `examples/typescript/fx_rgba_color`, invoke overlay actions for `r`, `g`, `b`, `a`, and `apply`, then assert the mod remains loaded and its status reports the native layout diagnostic. Invoke `reset` and assert the request is cleared.

- [ ] **Step 2: Verify RED**

Run: `cargo test --test contracts fx_rgba_color_mod`

Expected: test fails because the example directory does not exist.

- [ ] **Step 3: Implement the mod and package entry**

Use defaults `effectId = 2830`, `r = 0.2`, `g = 0.7`, `b = 1.0`, `a = 1.0`. Add sliders constrained to `0..1` with step `0.01`, Apply and Reset buttons, and a text widget showing `Applied`, `Armed for diagnostics`, or the rejection reason. Add the example directory to `ltsdk-package` beside `fx_settings`.

- [ ] **Step 4: Verify GREEN**

Run: `cargo test --test contracts fx_rgba_color_mod`

Expected: the example loads, handles actions, and clears state.

- [ ] **Step 5: Commit**

```text
git add examples/typescript/fx_rgba_color tests/contracts.rs src/bin/ltsdk-package.rs
git commit -m "feat: add fx RGBA color diagnostic mod"
```

### Task 5: Full verification and handoff for in-game discovery

**Files:**
- Modify if required by generated output: `README.md`, `docs/configuration.md`
- Verify: all files changed by Tasks 1-4

**Interfaces:**
- Consumes: complete prototype.
- Produces: a clean branch ready to push and an exact in-game smoke-test procedure.

- [ ] **Step 1: Generate and inspect the SDK**

Run: `cargo run --bin ltsdk-generate-sdk`

Confirm `rustts.sdk.ts` and `rustts.d.ts` contain `setRGBAColor` and `clearRGBAColor` only when the FX nightly contracts are registered by the generator's explicit all-enabled configuration.

- [ ] **Step 2: Run formatting and static checks**

Run: `cargo fmt --all --check`

Run: `cargo clippy --all-targets -- -D warnings`

Expected: both commands exit successfully.

- [ ] **Step 3: Run the complete test suite**

Run: `cargo test`

Expected: all unit and integration tests pass with default build parallelism. If only a known global-hook execution race occurs, rerun execution with `cargo test -- --test-threads=1` and record that distinction; do not restrict compilation jobs.

- [ ] **Step 4: Document the game smoke test**

Enable `[nightly] fx_enable = true`, install `fx_rgba_color`, apply effect `2830`, and collect `ltsdk2.log`. Success for this first safe stage is a matched local-owner/effect observation plus an explicit unvalidated-layout rejection and zero memory writes. Those logs provide the evidence needed to add a supported named layout in a follow-up commit.

- [ ] **Step 5: Commit final documentation if changed**

```text
git add README.md docs/configuration.md
git commit -m "docs: explain fx RGBA diagnostic smoke test"
```

- [ ] **Step 6: Review branch diff and push**

Run: `git diff --check`

Run: `git status -sb`

Run: `git log --oneline feat/nightly-features..HEAD`

Push only after the verification output is clean.
