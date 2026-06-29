# 08 - Quickstart modder

Ce document montre le chemin minimal pour ecrire un mod LTSDK-2.0 aujourd'hui.

## Layout

Le layout supporte volontairement la forme simple:

```text
OPPW4/
  plugins/
    sdk/
      sdk.dll
  mods/
    my_mod/
      mod.toml
      main.ts
      payload.bin
```

Le SDK charge les mods depuis `OPPW4/mods/<id>/mod.toml`.

## mod.toml

```toml
id = "whitebeard_moveset_ltsdk2"
name = "Whitebeard moveset replacement - LTSDK 2.0"
version = "0.1.0"
entry = "main.ts"
```

`entry` est relatif au dossier du mod.

## Trouver un personnage

```ts
const whitebeard = character.find("whitebeard").character;

if (!whitebeard) {
  log.info({ message: "whitebeard not found" });
}
```

`character.find` accepte la forme courte `character.find("whitebeard")` ou la forme explicite `character.find({ id: "whitebeard" })`. L'id canonique et les alias sont supportes; `whitebeard` resout vers `newgate`.

Pour explorer:

```ts
const playableWithMovesets = character.list({
  playableOnly: true,
  withMovesetsOnly: true,
  query: "white",
});

for (const entry of playableWithMovesets.characters) {
  log.info({ message: `${entry.id} -> ${entry.moveset?.entry ?? "no moveset"}` });
}
```

## Remplacer un moveset

```ts
const whitebeard = character.find("whitebeard").character;

if (whitebeard?.moveset) {
  const result = moveset.replace({
    characterId: whitebeard.id,
    payload: "whitebeard_moveset.bin",
  });

  log.info({
    message: `accepted=${result.accepted} entry=${result.entry ?? "none"} bytes=${result.payloadSize ?? 0}`,
  });
}
```

`payload` doit rester relatif a `mods/`. Les chemins absolus et les chemins avec `..` sont rejetes.

## Lire le joueur courant

```ts
const current = player.current({}).current;

log.info({
  message: `slot=${current.slot} character=${current.character?.id ?? "unknown"}`,
});
```

`player.current` utilise le provider runtime donne par le loader quand il existe. Sans provider, `character` vaut `null`.

## Ecouter les callbacks dans un mod charge en jeu

Les projets charges directement par LTSDK peuvent toujours utiliser `ctx.on`:

```ts
ctx.on("player.characterChanged", event => {
  log.info({ message: `current=${event.currentCharacterId}` });
});

ctx.on("game.tick", event => {
  if (event.frame % 60 === 0) {
    log.info({ message: `frame=${event.frame}` });
  }
});
```

Le SDK TypeScript genere expose aussi des helpers typés comme `player.onCharacterChanged(...)` et `game.onTick(...)`. Pour l'instant, ces helpers sont generes pour l'edition/typecheck; le boot in-game garde `ctx.on(...)` comme forme runtime la plus directe.

## Logs

Les logs LTSDK sont ecrits pres de la DLL:

```text
OPPW4/plugins/sdk/ltsdk2.log
```

Lignes utiles a chercher:

```text
initialize_runtime load mods done
moveset.replace accepted
linkdata replace registered
linkdata virtual open file=LINKDATA_A.BIN
```

`linkdata virtual open` confirme que le jeu a ouvert l'archive et que LTSDK sert la version reconstruite.

