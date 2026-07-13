# Architecture

LTSDK is deliberately a thin OPPW4 layer over RustTS.

```text
TypeScript mod
  -> generated oppw4 SDK
  -> LTSDK contracts
  -> RustTS runtime
  -> game loader / OPPW4
```

RustTS owns the TypeScript runtime, contract registry, callbacks, schemas, and generated
TypeScript declarations. LTSDK owns OPPW4-specific contracts, game data, file providers,
and examples.

This boundary keeps the public API small and makes game-specific code easier to test:

- `character`, `player`, `mission`, `difficulty`, `rank`, and `rewards` expose game state.
- `moveset` and `rdb` register file replacements through virtual file providers.
- `costume` builds RDB replacements from known costume data.
- `fx` and `overlay` are optional runtime integrations.

The public TypeScript surface is generated from Rust contract schemas. Do not hand-edit
generated files; regenerate them with `cargo run --bin ltsdk-generate-sdk -- generated`.
