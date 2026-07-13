# 07 - Etat actuel

Ce document note le point de verite actuel de LTSDK-2.0 apres la premiere validation en jeu et la premiere verticale RDB/costume.

## Ce qui marche maintenant

LTSDK-2.0 a passe une vraie verticale in-game:

```text
mod TypeScript -> RustTS -> contrat LTSDK -> moveset.replace -> provider LINKDATA -> OPPW4
```

Validation observee:

- `plugins/sdk/sdk.dll` est charge par le jeu.
- LTSDK-2.0 initialise `RustTS` sans bloquer le boot.
- Les mods sont lus depuis `mods/<mod_id>/mod.toml`. Les `.zip` projet avec `mod.toml` sont depackes dans le cache; les `.zip` legacy sont repackes in-place et restent des payload archives.
- Le script TypeScript `whitebeard_moveset` est execute.
- `character.find("whitebeard")` et `character.find({ id: "whitebeard" })` resolvent vers `newgate`.
- `moveset.replace(...)` enregistre un remplacement pour `LINKDATA_A.BIN`, entree `80`.
- Le provider virtuel LINKDATA sert le fichier reconstruit quand le jeu ouvre l'archive.
- Le remplacement de moveset Whitebeard est visible en jeu.

Cette preuve est importante: LTSDK-2.0 n'est plus seulement un planning ou un smoke test hors jeu. Il sait deja charger un mod TS et modifier une donnee jeu reelle via un contrat de haut niveau.

## Architecture confirmee

Le choix contract-first est valide.

LTSDK-2.0 doit rester une couche tres legere:

- contrats OPPW4 typés;
- donnees domaine propres;
- integration game/loader;
- exemples modder;
- logs et diagnostics.

Tout ce qui ressemble a une VM, un registry generique, un bridge JS, un generateur TS ou un systeme de callbacks generique doit rester dans `RustTS`.

La force du projet vient justement de cette separation:

```text
RustTS = moteur reutilisable
LTSDK-2.0 = vocabulaire OPPW4
```

## Fichiers jeu installes pour le test actuel

Layout de test actuel:

```text
<OPPW4_ROOT>\
  plugins\
    sdk\
      sdk.dll
      sdk.pdb
      plugin.toml
      oppw4-data\
      .ltsdk-cache\
      ltsdk2.log
  mods\
    whitebeard_moveset\
      mod.toml
      main.ts
      whitebeard_moveset.bin
```

Pour le loader actuel, on garde volontairement `plugins/sdk/sdk.dll`. Pas de layout plus complique tant que ce n'est pas necessaire. Le script `scripts/build-next-dll.ps1 -InstallGameRoot ...` nettoie les anciens fichiers packagés dans `plugins/sdk` avant copie, tout en preservant `.ltsdk-cache` et `ltsdk2.log`.

## Contrats actuels

Contrats presents aujourd'hui:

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
- `difficulty.current`
- `difficulty.onChanged`
- `rank.createCounter`
- `counter.useRequirements`
- `counter.current`
- `rank.onResult`
- `rewards.onGranted`
- `game.onTick`

La verticale resultat/rewards capture maintenant les helpers runtime historiques
sans recalculer le rang dans LTSDK : rang count, rang time, rang fusionne, rang
final, Berry, points d'equipage et medailles. Les hooks ne font que copier des
snapshots bornes ; les callbacks RustTS sont emis ensuite par la pompe runtime.
Les slots de rang inconnus conservent leur valeur brute. La mutation des Berry
reste volontairement desactivee tant que cette nouvelle integration n'a pas ete
revalidee en jeu.

Le contrat le plus prouve en jeu aujourd'hui reste `moveset.replace`, parce qu'il a ete observe visuellement dans OPPW4.

La verticale RDB/costume est maintenant branchee et testee hors jeu:

- `rdb.replace` valide les targets avec `name_hash_catalog.txt`;
- `rdb.replace` refuse directement les payloads absolus ou avec `..`, sans enregistrer de remplacement;
- le provider `ltsdk2.rdb` est enregistre par le boot FFI;
- le provider patch les index `.rdb` comme l'ancien patcher (`block + 0x18` size, `block + 0x2c` external flag);
- le provider ouvre et sert les payloads remplaces via `open_path/read/seek/size`;
- `costume.list` expose les slots/assets/textures connus depuis `oppw4-data/costumes.generated.json`;
- `costume.replace` resolve les costumes depuis `oppw4-data/costumes.generated.json`;
- `costume.replace` valide tout le batch RDB avant d'appliquer, donc un refus ne laisse pas de remplacement partiel;
- le template `examples/typescript/big_mom_costume_patch` est execute hors jeu avec payloads factices et enregistre deux remplacements RDB;
- les mods legacy sans `mod.toml` sont convertis en script TS qui appelle `rdb.replace`; les fichiers legacy nommes par hash (`0x.........g1t`) sont resolus automatiquement vers le nom catalogue RDB;
- `legacyStatus()` compte les remplacements RDB acceptes, pas seulement les fichiers legacy detectes.

Le service `discovery` possede maintenant la responsabilite mod/package: il decouvre les dossiers de mods, depack les `.zip` projet avec `mod.toml` dans le cache pour charger leur projet TS, genere le TS legacy quand un zip n'a pas de `mod.toml`, repack le `.zip` original avec le TS genere, puis fournit les scripts/projets a `RustTS`. Pour les zips legacy, discovery ne garde pas de copie durable des fichiers modeles/textures dans `.ltsdk-cache/discovery`: le zip original reste le payload archive, et `rdb.replace` peut lire l'entree zip en memoire via `ReplacementSource`. Le repack legacy preserve les entrees existantes, remplace les TS generes invalides/non UTF-8, et reste idempotent: si le TS genere existe deja dans le zip avec le meme contenu, le zip n'est pas reecrit. Les API publiques zip acceptent aussi les chemins relatifs a `mods/` et rejettent les chemins qui sortent de ce root. `rdb` ne depack/repack pas les zips; il execute seulement les remplacements demandes par le TS genere ou ecrit par le moddeur.

Verification locale actuelle: `cargo +nightly-2026-03-06 test` passe avec 44 tests lib et 25 tests contracts. Les commandes README principales ont ete validees avec le toolchain pin: `cargo build --lib`, `cargo run --bin ltsdk-generate-sdk -- <generated-dir>`, `cargo run --bin ltsdk-package -- <dist-dir>` et `cargo run --bin ltsdk-smoke-loader -- <dist-dir>`. Le chemin release/package/smoke passe aussi via `scripts\build-next-dll.ps1 -DistDir <temp-dist> -SkipTests`: generation costume data, build release, package dist, smoke loader, et boot du mod Whitebeard depuis le dist.

Ce qu'il manque pour dire que la partie costume est prouvee en jeu: un vrai mod costume/legacy `.g1t` a lancer dans OPPW4. On n'a pas fabrique de faux payload pour eviter un test dangereux.

## Phase current-status implementee

Les cinq priorites de cette note ont maintenant une premiere implementation propre:

1. `moveset.replace`
   - rejette les payloads vides;
   - rejette les chemins absolus et les chemins avec `..`;
   - accepte plusieurs remplacements sur des entries differentes;
   - retourne `payloadSize` et `patchCount`;
   - logge `moveset.replace accepted ... bytes=... patches=...`.

2. Donnees personnages
   - importe un snapshot local de `resources/character_bank/generated/characters.generated.json`;
   - expose les aliases, ids, runtime ids, model ids et entries moveset connues;
   - ajoute `character.list({ playableOnly, withMovesetsOnly, query })`.

3. Player/game runtime
   - `player.current` lit le callback loader `active_character`;
   - `player.onCharacterChanged` est emis quand le runtime id/sequence change;
   - `game.onTick` est emis par une boucle runtime legere.

4. Usage modder minimal
   - documente dans `docs/08-modder-quickstart.md`;
   - couvre `mods/<id>`, `.zip` projet, `mod.toml`, `character.find`, `character.list`, `costume.list`, `moveset.replace`, `costume.replace`, `rdb.replace`, callbacks et logs.

5. Integration loader simple
   - garde `plugins/sdk/sdk.dll`;
   - garde `mods/`;
   - garde `plugins/sdk/ltsdk2.log`;
   - nettoie les anciens fichiers packagés de `plugins/sdk` sans supprimer `.ltsdk-cache` ni `ltsdk2.log`;
   - n'ajoute pas d'ABI plugin externe.

## Prochains focus

Focus immediat:

1. Tester `rdb.replace` / `costume.replace` en jeu avec un vrai mod costume.
2. Ameliorer l'ergonomie modder autour de `costume.replace` sans deplacer la verite hors de `RustTS`.
3. Ajouter les prochains contrats domaine qui existaient deja dans l'ancien LTSDK, en gardant le meme modele:

```text
un contrat OPPW4 -> une donnee/source runtime claire -> un exemple TS -> un test
```

## Non-priorites maintenues

Pas maintenant:

- CI;
- Docusaurus complet;
- nouveau moteur VM;
- nouveau registry maison;
- ABI plugin externe;
- grosse foret de crates;
- port complet de l'ancien LTSDK;
- systeme de hooks/memory patches generalise.

## Definition de "utilisable"

On peut maintenant presenter LTSDK-2.0 comme utilisable en alpha si la promesse est formulee clairement:

> LTSDK-2.0 permet deja d'ecrire un mod TypeScript OPPW4 charge en jeu et de passer par des contrats haut niveau pour modifier un moveset. Il expose aussi une verticale RDB/costume testee hors jeu, prete a valider avec un vrai mod costume.

Ce n'est pas encore un SDK complet. C'est une base propre, testee en jeu pour LINKDATA et testee hors jeu pour RDB, avec une architecture qui peut grandir contrat par contrat.
