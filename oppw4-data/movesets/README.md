# Vanilla LINKDATA_A movesets

These are all 200 vanilla moveset candidates from entries `68` through `267` of the
provided unmodified `LINKDATA_A.BIN`. All have a valid 18-section moveset table.

- vanilla source SHA-256: `8431bb6dc4caca80eb65aeece0f87037ba82dae149451f61fcf6b3f0bab9c5f2`
- output directory: `vanilla/`
- filename convention: `{entry_id}-{character_id}.bin`

Entries without a validated character mapping use `{entry_id}-unknown.bin`. This keeps
the complete vanilla set available without inventing character names.

To inspect a payload as JSON, use the standalone Rust tool in
[`tools/linkdata_dumper`](../tools/linkdata_dumper/README.md):

```sh
cargo run --manifest-path oppw4-data/tools/linkdata_dumper/Cargo.toml -- json \
  oppw4-data/movesets/vanilla/68-luffy.bin --out 68-luffy.json
```
