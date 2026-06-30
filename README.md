# LTSDK-2.0

LTSDK-2.0 est le futur SDK OPPW4 léger construit au-dessus de `ts-vm-embed`.

Ce dossier a commencé comme une phase de planning. Il contient maintenant une première implémentation Rust volontairement petite: une seule crate `ltsdk`, des contrats OPPW4 typés, une mini-surface de données et un wrapper runtime fin autour de `ts-vm-embed`.

## Vision

LTSDK-2.0 doit fournir une API de scripting OPPW4 propre pour des mods TypeScript:

```ts
const whitebeard = character.find("whitebeard").character;

player.onCharacterChanged(event => {
  log.info(`current=${event.currentCharacterId}`);
});

if (whitebeard) {
  moveset.replace({ characterId: whitebeard.id, payload: "whitebeard_moveset.bin" });
}
```

Le moteur TypeScript, le registre de contrats, les callbacks et la génération du SDK TypeScript viennent de `ts-vm-embed`. LTSDK-2.0 ne réécrit pas de VM.

## Principe central

LTSDK-2.0 doit rester presque uniquement une couche de contrats OPPW4 au-dessus de `ts-vm-embed`. Sa valeur n'est pas de fournir un nouveau moteur, mais de nommer proprement les capacités du jeu: fonctions host, callbacks, types métier, données utiles et exemples modder.

Règle d'architecture: si une fonctionnalité ressemble à de la VM, du registry générique, de la génération TypeScript, du bridge JS ou du runtime abstrait, elle appartient probablement à `ts-vm-embed`, pas à LTSDK-2.0.

`ts-vm-embed` fournit:

- `TsVm`
- le host contract registry
- `typed_function`
- `typed_callback`
- `TsSchema`
- `write_sdk_files`
- la génération `tsvm.d.ts` et `tsvm.sdk.ts`
- les callbacks ergonomiques du style `combat.onHit(...)`

LTSDK-2.0 fournit au-dessus:

- les contrats OPPW4 réels
- les types métier OPPW4
- l'accès aux données propres du jeu
- les exemples de scripts/mods
- l'intégration légère dans `plugins/sdk/sdk.dll`

## Statut

Phase actuelle: **première implémentation contract-first validée en jeu**.

Le projet compile et teste une première verticale: contrats Rust -> registry `ts-vm-embed` -> SDK TypeScript généré -> callbacks via `ctx.on(...)`. Il a aussi validé une verticale in-game: mod TypeScript -> `moveset.replace` -> provider LINKDATA -> remplacement visible dans OPPW4. La verticale RDB/costume est testée hors jeu, y compris via le template `examples/typescript/big_mom_costume_patch` avec payloads factices.

Les anciens dossiers `oppw4-sdk` et `LTSDK` restent des sources d'information, pas des bases à modifier.

## Boot actuel

LTSDK-2.0 expose maintenant un début de shell `sdk.dll` minimal:

- `oppw4_sdk_core_initialize(init)` est le boot principal pour le loader OPPW4 actuel: il initialise les providers LINKDATA/RDB, lance le boot en thread, puis charge les mods sous `game_root/mods/<mod_id>/mod.toml` ou les `.zip` placés sous `game_root/mods/`.
- `ltsdk_core_initialize(init)` reste un boot direct/dev plus simple: il charge depuis `plugin_root` ou `plugin_root/mods` selon le dossier fourni.
- `ltsdk_core_load_mod_dir(path)` reste disponible pour charger explicitement un dossier de mod; il lit `mod.toml`, résout `entry`, puis charge le projet TypeScript avec `TsVm::load_script_project`.
- `ltsdk_core_shutdown()` arrête la VM.

Ce boot est testé hors jeu avec un dossier de mod réel et avec un `.zip` projet: `mod.toml` + `main.ts` + payload. Les tests prouvent les boucles suivantes:

```text
game_root/mods/<mod_id>/mod.toml -> main.ts -> TsVm -> character.find/moveset.replace -> ctx.on("player.characterChanged")
game_root/mods/<mod>.zip -> cache discovery -> main.ts -> rdb.replace -> payload du zip
```

Ce qui n'est pas encore branché: hooks mémoire génériques et données runtime complètes pour tous les domaines. `player.current`, `player.characterChanged`, `game.tick` et le patch LINKDATA via `moveset.replace` ont maintenant une première intégration légère.
## Package et smoke test

Construire la DLL:

```powershell
cargo build --manifest-path C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK-2.0\Cargo.toml --lib
```

Créer un layout installable hors jeu:

```powershell
cargo run --manifest-path C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK-2.0\Cargo.toml --bin ltsdk-package -- C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK-2.0\dist
```

Tester comme un mini modloader:

```powershell
cargo run --manifest-path C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK-2.0\Cargo.toml --bin ltsdk-smoke-loader -- C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK-2.0\dist
```

Le package contient volontairement seulement le mod de smoke Whitebeard, pas les templates dangereux ou incomplets:

```text
dist/
  plugins/
    sdk/
      sdk.dll
      plugin.toml
  generated/
    tsvm.d.ts
    tsvm.sdk.ts
  mods/
    whitebeard_moveset/
      mod.toml
      main.ts
      whitebeard_moveset.bin
```

Le smoke loader charge `dist/plugins/sdk/sdk.dll`, résout `oppw4_sdk_core_initialize`, passe le root jeu/package comme contexte, puis vérifie que le mod TypeScript démarre, que le log frais contient le remplacement Whitebeard, et que le template costume `big_mom_costume_patch` n'est pas packagé par accident.
## Utilisation développeur

Générer le SDK TypeScript depuis les contrats actuels:

```powershell
cargo run --manifest-path C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK-2.0\Cargo.toml --bin ltsdk-generate-sdk -- C:\tmp\ltsdk-generated
```

Cela écrit:

- `tsvm.d.ts`
- `tsvm.sdk.ts`

La génération passe par `ts-vm-embed`; LTSDK-2.0 ne possède pas son propre générateur.
## Documents

- `docs/00-inventory.md`: inventaire des sources inspectées.
- `docs/01-architecture.md`: architecture cible légère.
- `docs/02-recover-from-oppw4-sdk.md`: quoi récupérer de l'ancien SDK.
- `docs/03-recover-from-old-ltsdk.md`: quoi récupérer de l'ancien LTSDK.
- `docs/04-ts-vm-embed-integration.md`: comment brancher `ts-vm-embed`.
- `docs/05-first-contracts.md`: premiers contrats, avec statut de la première passe.
- `docs/06-non-goals.md`: ce qu'on ne fait pas dans la première passe.
- `docs/07-current-status.md`: état actuel après validation in-game et prochains focus.
- `docs/08-modder-quickstart.md`: usage minimal pour écrire un mod TypeScript LTSDK-2.0.
### Générer la prochaine DLL

Le chemin recommandé pour préparer une DLL testable est le script unique:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1
```

Il régénère `oppw4-data/costumes.generated.json`, lance les tests, build en release, puis package:

```text
dist/plugins/sdk/sdk.dll
dist/generated/tsvm.d.ts
dist/generated/tsvm.sdk.ts
```

Pour aller plus vite pendant une itération locale:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 -SkipTests
```

Pour installer directement dans le jeu:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 -InstallGameRoot "D:\SteamLibrary\steamapps\common\OPPW4"
```



