# 09 - Note de reprise

Cette note sert de point de reprise rapide pour LTSDK-2.0. Elle ne remplace pas `docs/07-current-status.md`; elle resume quoi est fait, quoi n'est pas encore prouve, et quoi faire ensuite sans casser l'architecture.

## Etat court

LTSDK-2.0 est une premiere alpha contract-first pour OPPW4. Le SDK charge des mods TypeScript via `RustTS`, expose des contrats OPPW4 typés, package une DLL simple en `plugins/sdk/sdk.dll`, et garde les mods sous `mods/`.

La base est propre et utilisable pour continuer contrat par contrat. Elle n'est pas encore un SDK complet, mais elle n'est plus seulement un planning.

## Ce qui est fait

### Runtime et loader

- `sdk.dll` est packagee sous `plugins/sdk/sdk.dll`.
- `ltsdk_oppw4_initialize` charge les mods depuis `game_root/mods`.
- `ltsdk_core_initialize` reste disponible pour le boot direct/dev.
- Le boot initialise les providers LINKDATA/RDB et le runtime `RustTS` sans bloquer le lancement.
- Les logs vont dans `plugins/sdk/ltsdk2.log`.
- Le cache runtime reste sous `plugins/sdk/.ltsdk-cache`.

### Discovery mods

- Discovery lit les dossiers `mods/<id>/mod.toml`.
- Discovery lit les `.zip` places directement sous `mods/`.
- Les zips projet avec `mod.toml` sont depackes dans le cache discovery, puis charges comme projets TS.
- Les zips legacy sans `mod.toml` peuvent recevoir un TS genere dans `.ltsdk-generated/<id>.ts`.
- Les fichiers legacy nommes par hash (`0x.........g1t`) sont resolus via le catalogue RDB avant generation du `rdb.replace`.
- Le repack legacy modifie le `.zip` original in-place; il ne cree pas de copie durable `.ltsdk.zip`.
- Le cache garde les dossiers depackes necessaires aux zips projet avec `mod.toml`; pour les zips legacy, le dossier temporaire de repack est supprime apres reecriture du zip original.
- Les `.zip` contenus dans un mod restent des payloads normaux apres depack.
- `rdb` ne depack/repack pas les zips; discovery fournit les scripts, payload roots et payload archives au runtime.

### Contrats TypeScript exposes

- `log.info`
- `character.find`
- `character.list`
- `moveset.replace`
- `rdb.replace`
- `costume.list`
- `costume.replace`
- `player.current`
- `player.onCharacterChanged`
- `mission.current`
- `mission.onStart`
- `mission.onEnd`
- `rank.createCounter`
- `rank.counter.useForCount`
- `rank.counter.add`
- `rank.counter.setRequirements`
- `rank.counter.current`
- `game.onTick`

### Donnees OPPW4

- Les personnages viennent du snapshot importe dans `src/data/characters.generated.json`.
- Les costumes viennent de `oppw4-data/costumes.generated.json`.
- `character.find("whitebeard")` resout vers `newgate`.
- `character.list` filtre par jouable, moveset et query.
- `costume.list` expose les slots/assets/textures connus pour aider avant `costume.replace`.

### LINKDATA / movesets

- `moveset.replace` valide les payloads.
- Les chemins absolus, vides ou avec `..` sont refuses.
- Les remplacements multiples sur entries differentes sont supportes.
- Le provider LINKDATA virtuel sert le fichier reconstruit au jeu.
- La verticale Whitebeard moveset a ete observee en jeu.

### RDB / costumes

- `rdb.replace` valide les targets avec `oppw4-data/name_hash_catalog.txt`.
- `rdb.replace` refuse les payloads absolus ou avec `..` avant d'enregistrer quoi que ce soit.
- Le provider `ltsdk2.rdb` est enregistre au boot FFI.
- Le provider patch les index `.rdb` comme l'ancien patcher.
- `costume.replace` resolve des targets via les donnees costume.
- `costume.replace` valide tout le batch avant d'appliquer; pas de remplacement partiel si une entree est invalide.
- Le template `examples/typescript/big_mom_costume_patch` passe hors jeu avec payloads factices.

### Packaging et hygiene repo

- Toolchain pin: `nightly-2026-03-06` via `rust-toolchain.toml`.
- `.gitattributes` force les LF et marque DLL/PDB/G1T/G1M/ZIP comme binaires.
- `.gitignore` couvre les artefacts locaux principaux: `target`, `generated`, `dist`, `.ltsdk-cache`, logs et DLL/PDB racine.
- Les commandes README principales ont ete smoke-testees.

## Ce qui est prouve

- En jeu: chargement de `plugins/sdk/sdk.dll` et remplacement visible du moveset Whitebeard via LINKDATA.
- Hors jeu: `cargo test` passe avec 44 tests lib et 25 tests contracts.
- Hors jeu: génération SDK TS via `write_sdk_files` expose les contrats LTSDK.
- Hors jeu: package + smoke loader bootent le mod Whitebeard depuis un dist.
- Hors jeu: discovery zip/legacy repack le zip original et ne garde pas de copie archive ou payload root durable dans le cache.
- Hors jeu: RDB/costume fonctionnent avec fixtures et payloads factices.

## Ce qui n'est pas encore prouve

- `rdb.replace` / `costume.replace` avec un vrai mod costume observe dans OPPW4.
- Les mappings costume sont utiles mais pas parfaits; certains assets peuvent rester ambigus ou mal nommes.
- `player.current` et callbacks player/game ont une integration legere, mais pas encore une couverture runtime complete pour tous les cas jeu.
- Tous les domaines de l'ancien LTSDK ne sont pas rebranches.
- La doc publique type Docusaurus n'existe pas encore.
- La CI est volontairement repoussee.

## A faire ensuite

Priorite immediate:

1. Tester un vrai mod costume/legacy en jeu.
2. Si le test costume marche, noter la preuve dans `docs/07-current-status.md` et ajouter un exemple modder plus credible.
3. Si le test costume echoue, corriger la couche RDB/costume sans deplacer la responsabilite zip vers `rdb`.

Priorite proche:

1. Ameliorer l'ergonomie costume autour de `costume.list` et `costume.replace`.
2. Ajouter un exemple TS qui utilise `costume.list` pour choisir une texture avant remplacement.
3. Ajouter des contrats domaine uniquement quand on a une source de donnees claire et un test.
4. Garder la documentation modder dans `docs/08-modder-quickstart.md` a jour a chaque nouveau contrat.

Plus tard:

1. Docusaurus ou site docs friendly.
2. CI.
3. Contrats domaines supplementaires: rank, rewards, mission, costume helpers plus hauts niveau.
4. Meilleure generation/maintenance de `oppw4-data` si les mappings deviennent trop approximatifs.

## Regles a ne pas casser

- LTSDK-2.0 reste principalement une couche de contrats OPPW4.
- Ne pas reimplementer de VM, registry generique, bridge JS ou systeme de callbacks dans LTSDK.
- `RustTS` reste la source de verite pour VM/registry/callbacks/SDK TS genere.
- Discovery possede les dossiers mods, zips, legacy et generation TS legacy.
- `rdb` execute des remplacements; il ne depack/repack pas de zip.
- Garder le layout simple: `plugins/sdk/sdk.dll` et `mods/`.
- Pas d'ABI plugin externe tant que ce n'est pas necessaire.
- Pas de foret de crates; une crate monolithique reste le bon choix pour l'instant.

## Commandes utiles

```powershell
cargo test
cargo run --bin ltsdk-generate-sdk -- generated
cargo run --bin ltsdk-package -- dist
cargo run --bin ltsdk-smoke-loader -- dist
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 -SkipTests
```

Pour installer dans le jeu local:

```powershell
$env:OPPW4_ROOT = "D:\SteamLibrary\steamapps\common\OPPW4"
powershell -ExecutionPolicy Bypass -File scripts\build-next-dll.ps1 -InstallGameRoot $env:OPPW4_ROOT
```

## Dernier commit connu lors de cette note

```text
6c2e812 add costume list contract
```
