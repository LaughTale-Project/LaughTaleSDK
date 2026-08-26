# Modding guide

## Mod layout

LTSDK loads folder mods from `OPPW4/mods/<mod-id>/mod.toml`. It also supports project
ZIPs placed directly in `OPPW4/mods/`.

```text
OPPW4/
  plugins/sdk/sdk.dll
  mods/
    my_mod/
      mod.toml
      main.ts
      payload.bin
```

Every project needs a unique `id` and a TypeScript `entry` file:

```toml
id = "my_mod"
name = "My LTSDK mod"
version = "0.1.0"
entry = "main.ts"
```

## Find characters

```ts
import { character, log } from "oppw4";

const result = character.find("whitebeard");
if (result.character) {
  log.info({ message: `${result.character.id} uses entry ${result.character.moveset?.entry}` });
}
```

`character.find` accepts canonical IDs and supported aliases. Use `character.list` to
inspect the known roster.

## Replace a moveset

Place a binary payload beside `main.ts`, then call `moveset.replace`:

```ts
import { moveset } from "oppw4";

const result = moveset.replace({
  characterId: "newgate",
  payload: "whitebeard_moveset.bin",
});
```

The payload must be inside the current mod (or its project ZIP). Absolute paths and
paths containing `..` are rejected.

Vanilla payloads are available under `oppw4-data/movesets/vanilla`. Inspect one with:

```powershell
cargo run --manifest-path oppw4-data/tools/linkdata_dumper/Cargo.toml -- `
  json oppw4-data/movesets/vanilla/68-luffy.bin --out luffy.json
```

## Replace a costume asset

Use `costume.replace` when the character, slot, and texture type are known:

```ts
import { costume } from "oppw4";

costume.replace({
  characterId: "newgate",
  slot: "default",
  textures: [{ part: "hair", usage: "albedo", payload: "newgate_hair.g1t" }],
});
```

For an exact RDB file replacement, use `rdb.replace` with a target from the known RDB
catalogue. See `examples/typescript/big_mom_costume_patch` for a complete example.

## Events and logs

```ts
import { game, log, player } from "oppw4";

player.onCharacterChanged(event => {
  log.info({ message: `Character changed: ${event.currentCharacterId}` });
});

game.onTick(event => {
  if (event.frame % 60 === 0) log.info({ message: `Frame ${event.frame}` });
});
```

The runtime log is written next to the SDK DLL, normally at
`OPPW4/plugins/sdk/ltsdk2.log`. Search it for `accepted`, `rejected`, and `failed`.

## Dialogue speed

Set a timer multiplier from TypeScript. `1` is the normal speed, `2` is twice as fast,
and `0` enables the instant behavior from the legacy Fast Dialogue table:

```ts
import { dialogue, log } from "oppw4";

const result = dialogue.speed({ speed: 2 });
if (!result.accepted) {
  log.warn({ message: `Dialogue speed unavailable: ${result.reason ?? "unknown error"}` });
}
```

Call `dialogue.disable({})` to restore the original instructions. The signatures are checked
against the tested OPPW4 build before any memory patch is applied.

The complete TypeScript example in `examples/typescript/dialogue_speed` also registers a
`Dialogue` tab in the F10 debug window, so the multiplier can be changed without reloading
the mod.

## FPS target

The FPS unlocker can be configured from TypeScript instead of forcing a fixed `120`:

```ts
import { fps } from "oppw4";

fps.set({ fps: 144 });
fps.disable({});
```

See `examples/typescript/fps_limit` for a debug-window slider that changes the target at
runtime.

## Start from an example

The `examples/typescript/` directory contains working templates. Copy one into your
game's `mods/` directory, change its `id`, and replace the placeholder payloads with
your own files.

## Enabling experimental APIs

Experimental APIs may appear in the generated TypeScript declarations while remaining
unavailable in the running game. Enable the required group in
`plugins/sdk/config.toml`, then restart the game:

```toml
[nightly]
fx_enable = false
koby_enable = false
mission_enable = false
difficulty_enable = false
rank_enable = false
rewards_enable = false
overlay_enable = false
```

Change only the groups your mod needs to `true`. Disabled groups do not register their
contracts, so importing one of them at runtime fails instead of silently installing its hooks.
