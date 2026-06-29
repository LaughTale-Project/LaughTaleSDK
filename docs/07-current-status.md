# 07 - Etat actuel

Ce document note le point de verite actuel de LTSDK-2.0 apres la premiere validation en jeu.

## Ce qui marche maintenant

LTSDK-2.0 a passe une vraie verticale in-game:

```text
mod TypeScript -> ts-vm-embed -> contrat LTSDK -> moveset.replace -> provider LINKDATA -> OPPW4
```

Validation observee:

- `plugins/sdk/sdk.dll` est charge par le jeu.
- LTSDK-2.0 initialise `ts-vm-embed` sans bloquer le boot.
- Les mods sont lus depuis `mods/<mod_id>/mod.toml`.
- Le script TypeScript `whitebeard_moveset` est execute.
- `character.find({ id: "whitebeard" })` resout vers `newgate`.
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

Tout ce qui ressemble a une VM, un registry generique, un bridge JS, un generateur TS ou un systeme de callbacks generique doit rester dans `ts-vm-embed`.

La force du projet vient justement de cette separation:

```text
ts-vm-embed = moteur reutilisable
LTSDK-2.0 = vocabulaire OPPW4
```

## Fichiers jeu installes pour le test actuel

Layout de test actuel:

```text
D:\SteamLibrary\steamapps\common\OPPW4\
  plugins\
    sdk\
      sdk.dll
  mods\
    whitebeard_moveset\
      mod.toml
      main.ts
      whitebeard_moveset.bin
```

Pour le loader actuel, on garde volontairement `plugins/sdk/sdk.dll`. Pas de layout plus complique tant que ce n'est pas necessaire.

## Contrats actuels

Contrats deja presents dans la premiere passe:

- `log.info`
- `character.find`
- `character.list`
- `moveset.replace`
- `player.current`
- `player.onCharacterChanged`
- `game.onTick`

Le contrat le plus prouve en jeu aujourd'hui est `moveset.replace`.

Les autres contrats existent comme surface SDK/testable, mais doivent encore etre relies a de vraies donnees runtime du jeu quand on en aura besoin.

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
   - couvre `mods/<id>`, `mod.toml`, `character.find`, `character.list`, `moveset.replace`, callbacks et logs.

5. Integration loader simple
   - garde `plugins/sdk/sdk.dll`;
   - garde `mods/`;
   - garde `plugins/sdk/ltsdk2.log`;
   - n'ajoute pas d'ABI plugin externe.

## Prochains focus

Apres cette phase, le prochain travail naturel est d'ajouter des contrats domaine qui existaient deja dans l'ancien LTSDK, en gardant le meme modele:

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

> LTSDK-2.0 permet deja d'ecrire un mod TypeScript OPPW4 charge en jeu et de passer par des contrats haut niveau pour modifier un moveset.

Ce n'est pas encore un SDK complet. C'est une base propre, testee en jeu, avec une architecture qui peut grandir contrat par contrat.
