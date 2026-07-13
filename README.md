# LTSDK-2.0

LTSDK-2.0 est le futur SDK OPPW4 léger construit au-dessus de `RustTS`.

Ce dossier a commencé comme une phase de planning. Il contient maintenant une première implémentation Rust volontairement petite: une seule crate `ltsdk`, des contrats OPPW4 typés, une mini-surface de données et un wrapper runtime fin autour de `RustTS`.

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

Le moteur TypeScript, le registre de contrats, les callbacks et la génération du SDK TypeScript viennent de `RustTS`. LTSDK-2.0 ne réécrit pas de VM.

## Principe central

LTSDK-2.0 doit rester presque uniquement une couche de contrats OPPW4 au-dessus de `RustTS`. Sa valeur n'est pas de fournir un nouveau moteur, mais de nommer proprement les capacités du jeu: fonctions host, callbacks, types métier, données utiles et exemples modder.

Règle d'architecture: si une fonctionnalité ressemble à de la VM, du registry générique, de la génération TypeScript, du bridge JS ou du runtime abstrait, elle appartient probablement à `RustTS`, pas à LTSDK-2.0.

`RustTS` fournit:

- `RustTs`
- le host contract registry
- `typed_function`
- `typed_callback`
- `TsSchema`
- `write_sdk_files`
- la génération `rustts.d.ts` et `rustts.sdk.ts`
- les callbacks ergonomiques du style `combat.onHit(...)`

LTSDK-2.0 fournit au-dessus:

- les contrats OPPW4 réels
- les types métier OPPW4
- l'accès aux données propres du jeu
- les exemples de scripts/mods
- l'intégration légère dans `plugins/sdk/sdk.dll`

## Statut

Phase actuelle: **première implémentation contract-first validée en jeu**.

Le projet compile et teste une première verticale: contrats Rust -> registry `RustTS` -> SDK TypeScript généré -> callbacks via `ctx.on(...)`. Il a aussi validé une verticale in-game: mod TypeScript -> `moveset.replace` -> provider LINKDATA -> remplacement visible dans OPPW4. La verticale RDB/costume est testée hors jeu, y compris via le template `examples/typescript/big_mom_costume_patch` avec payloads factices.

Les anciens dossiers `oppw4-sdk` et `LTSDK` restent des sources d'information, pas des bases à modifier.

Note dépendance locale: tant que `RustTS` n'est pas publié ou vendorizé, `Cargo.toml` pointe vers un checkout local. Adapter le `path` de `rustts` à votre machine avant de build si nécessaire.

## Boot actuel

LTSDK-2.0 expose maintenant un début de shell `sdk.dll` minimal:

- `ltsdk_oppw4_initialize(init)` est le boot principal pour le loader OPPW4 actuel: il initialise les providers LINKDATA/RDB, lance le boot en thread, puis charge les mods sous `game_root/mods/<mod_id>/mod.toml` ou les `.zip` placés sous `game_root/mods/`.
- `ltsdk_core_initialize(init)` reste un boot direct/dev plus simple: il charge depuis `plugin_root` ou `plugin_root/mods` selon le dossier fourni.
- `ltsdk_core_load_mod_dir(path)` reste disponible pour charger explicitement un dossier de mod; il lit `mod.toml`, résout `entry`, puis charge le projet TypeScript avec `RustTs::load_script_project`.
- `ltsdk_core_shutdown()` arrête la VM.

Ce boot est testé hors jeu avec un dossier de mod réel et avec un `.zip` projet: `mod.toml` + `main.ts` + payload. Les tests prouvent les boucles suivantes:

```text
game_root/mods/<mod_id>/mod.toml -> main.ts -> RustTs -> character.find/moveset.replace -> ctx.on("player.characterChanged")
game_root/mods/<mod>.zip -> cache discovery -> main.ts -> rdb.replace -> payload du zip
```

Ce qui n'est pas encore branché: hooks mémoire génériques et données runtime complètes pour tous les domaines. `player.current`, `player.characterChanged`, `game.tick` et le patch LINKDATA via `moveset.replace` ont maintenant une première intégration légère.

La verticale mission/rang possède aussi une première implémentation ciblée :
`mission.current`, `mission.onStart`, `mission.onEnd` et un `RankCounter`
TypeScript peuvent remplacer le grade produit par le helper vanilla `count`.
Les mutations de rewards et le catalogue nommé des missions restent documentés
comme travaux suivants dans `docs/10-legacy-feature-gap.md`.

La difficulté courante et ses changements sont maintenant exposés par
`difficulty.current` / `difficulty.onChanged`. Le résultat vanilla et les
récompenses de fin de mission sont exposés en lecture seule par `rank.onResult`
et `rewards.onGranted` (Berry, points d'équipage et médailles). Les signatures
doivent encore être validées dans le jeu cible avant d'activer les mutations de
récompenses.

Un premier overlay eGUI DirectX 9 est également intégré. `F10` affiche une
fenêtre dont les tabs sont enregistrés par les mods TypeScript via
`overlay.registerTab(...)`; les boutons remontent par `overlay.onAction(...)`.
Le flag debug du loader ajoute un tab natif avec les informations runtime,
mission, personnage et remplacements de fichiers. Voir
`docs/13-overlay-egui.md` et l'exemple `examples/typescript/overlay_status`.

## Package et smoke test

Le repo pin le toolchain stable dans `rust-toolchain.toml` (`1.96`). Depuis la racine du repo, `cargo` utilisera donc le même toolchain que le script de build.

Construire la DLL:

```powershell
cargo build --lib
```

Créer un layout installable hors jeu:

```powershell
cargo run --bin ltsdk-package -- dist
```

Tester comme un mini modloader:

```powershell
cargo run --bin ltsdk-smoke-loader -- dist
```

Le package contient volontairement seulement le mod de smoke Whitebeard, pas les templates dangereux ou incomplets:

```text
dist/
  plugins/
    sdk/
      sdk.dll
      plugin.toml
  generated/
    rustts.d.ts
    rustts.sdk.ts
  mods/
    whitebeard_moveset/
      mod.toml
      main.ts
      whitebeard_moveset.bin
```

Le smoke loader charge `dist/plugins/sdk/sdk.dll`, résout `ltsdk_oppw4_initialize`, passe le root jeu/package comme contexte, puis vérifie que le mod TypeScript démarre, que le log frais contient le remplacement Whitebeard, et que le template costume `big_mom_costume_patch` n'est pas packagé par accident.

## Utilisation développeur

Générer le SDK TypeScript depuis les contrats actuels:

```powershell
cargo run --bin ltsdk-generate-sdk -- generated
```

Cela écrit:

- `rustts.d.ts`
- `rustts.sdk.ts`

La génération passe par `RustTS`; LTSDK-2.0 ne possède pas son propre générateur.

## Documents

- `docs/00-inventory.md`: inventaire des sources inspectées.
- `docs/01-architecture.md`: architecture cible légère.
- `docs/02-recover-from-oppw4-sdk.md`: quoi récupérer de l'ancien SDK.
- `docs/03-recover-from-old-ltsdk.md`: quoi récupérer de l'ancien LTSDK.
- `docs/04-RustTS-integration.md`: comment brancher `RustTS`.
- `docs/05-first-contracts.md`: premiers contrats, avec statut de la première passe.
- `docs/06-non-goals.md`: ce qu'on ne fait pas dans la première passe.
- `docs/07-current-status.md`: état actuel après validation in-game et prochains focus.
- `docs/08-modder-quickstart.md`: usage minimal pour écrire un mod TypeScript LTSDK-2.0.
- `docs/10-legacy-feature-gap.md`: différentiel priorisé des fonctionnalités intéressantes encore absentes, avec sources et APIs cibles.
- `docs/11-mission-rank-counter.md`: contrats mission et compteur de rang custom, cycle de vie et limites actuelles.
- `docs/12-mission-runtime-ids.md`: IDs mémoire des missions, points à confirmer en jeu et plan du mission debug finder.

### Générer la prochaine DLL

Le chemin recommandé pour préparer une DLL testable est le script unique:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1
```

Il régénère `oppw4-data/costumes.generated.json`, lance les tests, build en release, puis package:

```text
dist/plugins/sdk/sdk.dll
dist/generated/rustts.d.ts
dist/generated/rustts.sdk.ts
```

Pour aller plus vite pendant une itération locale:

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 -SkipTests
```

Pour installer directement dans le jeu:

```powershell
$env:OPPW4_ROOT = "C:\Games\OPPW4"
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 -InstallGameRoot $env:OPPW4_ROOT
```
