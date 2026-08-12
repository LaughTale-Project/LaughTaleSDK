# LaughTaleSDK

LaughTaleSDK is a Windows x64 scripting SDK for **One Piece: Pirate Warriors 4**.
It loads TypeScript mods through RustTS and provides safe, typed entry points for
common modding tasks such as character queries, moveset replacement, RDB asset
replacement, effects, mission events, rank counters, and an optional debug overlay.

> This project is under active development. Use a copy of your game files and expect
> game updates to require SDK updates.

## What you need

- Windows x64 and a legal installation of OPPW4
- Rust `1.96` (installed automatically by `rustup` when needed)
- The compatible game loader that calls `ltsdk_oppw4_initialize`

## Build and package

From PowerShell at the repository root:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1
```

The script generates costume data, runs tests, builds the release DLL, and creates:

```text
dist/
  plugins/sdk/sdk.dll
  generated/rustts.d.ts
  generated/rustts.sdk.ts
  mods/whitebeard_moveset/
```

To build faster while iterating locally, skip tests with `-SkipTests`. To install the
packaged SDK into a game directory, pass `-InstallGameRoot`:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 `
  -InstallGameRoot "C:\Games\OPPW4"
```

## Write your first mod

Create `OPPW4/mods/my_first_mod/` with these files:

```text
my_first_mod/
  mod.toml
  main.ts
```

```toml
# mod.toml
id = "my_first_mod"
name = "My first LTSDK mod"
version = "0.1.0"
entry = "main.ts"
```

```ts
// main.ts
import { character, log, player } from "oppw4";

const luffy = character.find("luffy").character;
log.info({ message: `Luffy found: ${luffy !== null}` });

player.onCharacterChanged(event => {
  log.info({ message: `Current character: ${event.currentCharacterId}` });
});
```

See [Modding guide](docs/MODDING.md) for movesets, costumes, payloads, and callbacks.

## Included data and tools

- [Vanilla movesets](oppw4-data/movesets/README.md): extracted binary movesets and a
  JSON inspection tool.
- [Yamato LINKDATA research](docs/LINKDATA_YAMATO_RESEARCH.md): current mapping and
  resource-ID investigation notes.
- [Examples](examples/typescript): small TypeScript mods for each supported area.
- [Development guide](docs/DEVELOPMENT.md): test, package, and release workflow.
- [Architecture](docs/ARCHITECTURE.md): the boundary between LTSDK and RustTS.

## Supported features

| Area | Status |
| --- | --- |
| TypeScript mod loading, folders, and `.zip` projects | Supported |
| Character lookup and player events | Supported |
| LINKDATA moveset replacement | Supported |
| RDB/costume file replacement | Supported |
| FX registration | Experimental |
| Mission, difficulty, rewards, and rank events | Read-only / experimental |
| DirectX 9 overlay (`F10`) | Experimental |

“Experimental” means the API exists but still needs validation across game builds.

Experimental Rust contracts and their native hooks are disabled by default. On first OPPW4
startup, LTSDK creates `plugins/sdk/config.toml` with the available switches:

```toml
[nightly]
fx_enable = false
mission_enable = false
difficulty_enable = false
rank_enable = false
rewards_enable = false
overlay_enable = false
```

Set a switch to `true` and restart the game to enable that feature. A disabled group does not
register its RustTS contracts or install/start its native hooks, workers, preludes, or event
polling. Generated SDK declarations still include experimental APIs so mods can be authored
against builds where the corresponding switch is enabled.

### FX RGBA diagnostic mod

The `examples/typescript/fx_rgba_color` mod exposes `fx.setRGBAColor` through an overlay with
effect-ID and RGBA controls. Enable `nightly.fx_enable`, install the example, apply effect `2830`
for the local player, and inspect `plugins/sdk/ltsdk2.log` for `fx_rgba` entries.

The current safe prototype identifies matching aura updates and records a bounded 64-byte
snapshot through the loader memory API. It deliberately reports that the layout is unvalidated
and performs no RGBA memory write. The captured log is the evidence required to validate a named
game-build layout before enabling actual recoloring.

## Contributing and security

See [CONTRIBUTING.md](CONTRIBUTING.md) for the Windows validation and memory-hook rules.
Please use the process in [SECURITY.md](SECURITY.md) to report vulnerabilities privately.

## License and attribution

This repository contains SDK code and metadata, not game files. Do not redistribute
copyrighted OPPW4 assets or use the SDK to circumvent ownership requirements.
