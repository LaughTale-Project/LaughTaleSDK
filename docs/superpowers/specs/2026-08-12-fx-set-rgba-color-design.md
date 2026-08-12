# `fx.setRGBAColor` design

## Goal

Add an experimental Rust-backed FX API that changes an observed effect's RGBA color before the effect reaches rendering. The first supported target is the local player's aura, filtered by effect ID. The implementation must reuse the existing native aura update detour and must not hook DirectX globally unless the game-side FX data proves insufficient.

## Public API

```ts
fx.setRGBAColor({
  effectId: 2830,
  target: "localPlayer",
  color: { r: 0.2, g: 0.7, b: 1.0, a: 1.0 },
});

fx.clearRGBAColor();
```

The four channels are finite floating-point values clamped to `0.0..=1.0`. The initial backend accepts only `target: "localPlayer"`. The API name stays generic; unsupported FX layouts return a diagnostic failure instead of guessing an address.

Both contracts are part of the existing `fx` nightly feature. When `fx_enable = false`, neither contract is registered and no color probe or hook is installed.

## Native architecture

The current `aura_update_detour` already observes the natural effect ID, the FX owner, and the effect instance before calling the original game function. It remains the interception point.

The implementation adds an immutable RGBA request to the shared FX state and diagnostic observations for candidate material/color storage. The detour applies a request only when all filters match:

1. FX nightly support is active.
2. A color request exists.
3. The observed effect ID equals the requested ID.
4. The observed owner equals the local player's FX owner.
5. A supported and validated color layout was identified.

The hook saves the natural RGBA values, writes the requested values immediately around the original aura update call, and restores the natural values afterward. This prevents the change leaking into unrelated effects that reuse the same update path.

## Safe discovery

The game structure's RGBA offset is not yet confirmed. The first implementation therefore separates observation from mutation:

- record bounded diagnostic snapshots from the already validated FX/effect pointers;
- reject null, misaligned, non-readable, non-finite, or implausible candidates;
- identify a layout by stable evidence across repeated updates;
- allow writes only for a named, explicitly validated layout/signature;
- report `accepted = false` with a useful reason while no layout is validated.

There will be no blind pointer scan and no arbitrary write based only on values that resemble four floats. If no reliable CPU-side RGBA field exists, the next separately designed backend may inspect the effect's D3D11 constant buffer; that is outside this prototype.

## Example mod

Add `examples/typescript/fx_rgba_color` with an overlay tab containing effect ID, R/G/B/A sliders, Apply, and Reset. It calls only `fx.setRGBAColor` and `fx.clearRGBAColor`, and displays the native diagnostic result.

## Errors and diagnostics

Contract errors are returned as normal output with `accepted`, the requested color, and an optional reason. Native logs include effect ID, filter outcome, observed layout status, and apply counters. Raw pointer values are diagnostic-only and are never exposed to TypeScript.

## Testing

- schema and validation tests for RGBA inputs;
- contract registration tests for `fx_enable` on and off;
- pure tests for effect/owner/layout filter decisions;
- state tests for set, replace, and clear behavior;
- generated SDK assertions for both functions;
- TypeScript example loading test;
- formatting, full Rust tests, and Clippy before push.

Actual visual recoloring requires an in-game smoke test. Until a layout is confirmed on the supported executable, the safe expected result is a diagnostic rejection rather than an unsafe memory write.
