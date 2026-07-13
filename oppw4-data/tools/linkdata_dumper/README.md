# linkdata-dumper

Standalone Rust utility for OPPW4 `LINKDATA_A.BIN` files and extracted payloads.

Build or run it from this directory:

```sh
cargo run --release -- extract /path/to/LINKDATA_A.BIN --out ../../movesets/exported
cargo run --release -- json ../../movesets/custom/68-luffy.bin --out 68-luffy.json
```

`extract` writes raw `.bin` payloads. By default it keeps only moveset candidates:
entries with a valid table of 18 sections. Add `--all` to export every archive entry.

`json` converts one extracted binary payload to structured JSON. It preserves each
section's index, byte range, and little-endian 32-bit words in hexadecimal; no
game-field names are guessed.
