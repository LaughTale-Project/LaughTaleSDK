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

Le SDK charge les mods depuis `OPPW4/mods/<id>/mod.toml`. Un mod projet peut aussi etre distribue en `.zip` sous `OPPW4/mods/`: discovery le depack dans le cache et charge son `mod.toml` depuis ce dossier cache.

## mod.toml

```toml
id = "whitebeard_moveset_ltsdk2"
name = "Whitebeard moveset replacement - LTSDK 2.0"
version = "0.1.0"
entry = "main.ts"
```

`entry` est relatif au dossier du mod. `id` doit etre unique parmi les mods decouverts; LTSDK refuse le chargement si deux mods exposent le meme id.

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

`payload` doit rester relatif aux roots de payload decouverts (`mods/`, dossier du mod, cache zip projet, archive zip legacy). Les chemins absolus et les chemins avec `..` sont rejetes. Si un nom court comme `hair.g1t` existe dans plusieurs mods, LTSDK refuse l'ambiguite: utiliser un chemin plus precis.

## Lire un payload depuis TypeScript

`payload.read` expose un payload du mod comme `Uint8Array`. C'est utile pour
inspecter, parser ou verifier un fichier cote TypeScript sans envoyer un gros
tableau JSON a travers le pont host.

```ts
import { payload } from "oppw4";

const file = payload.read({ payload: "whitebeard_moveset.bin" });
log.info({
  message: `${file.payload} bytes=${file.bytes.byteLength} magic=${file.bytes[0]}`,
});
```

La resolution de chemin est la meme que pour `moveset.replace` et
`rdb.replace`: le payload doit rester relatif aux roots decouverts.

## Remplacer un fichier RDB exact

Pour un remplacement direct, utiliser `rdb.replace`:

```ts
rdb.replace({
  target: "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
  payload: "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
});
```

`target` doit etre un nom de fichier connu du catalogue RDB. `payload` reste relatif aux roots de payload decouverts; les chemins absolus et les chemins avec `..` sont refuses. Utiliser un chemin plus precis si plusieurs mods contiennent le meme nom de fichier.

## Explorer les costumes

Avant de remplacer un costume, `costume.list` permet de voir les slots, assets et textures connus par LTSDK:

```ts
const slots = costume.list({ characterId: "big_mom" });

for (const slot of slots.costumes) {
  log.info({ message: `${slot.id} -> ${slot.assetStem}` });
}

const defaultSlot = costume.list({ characterId: "big_mom", slot: "default" });
const hairTextures = defaultSlot.costumes[0]?.textures.filter(texture => texture.part === "hair") ?? [];
```

`slot` est optionnel. Sans `slot`, LTSDK renvoie tous les costumes connus du personnage; avec `slot`, il filtre uniquement ce costume. Cette liste vient de `oppw4-data/costumes.generated.json`, donc elle sert aussi a comprendre quand il faut utiliser l'echappatoire exacte `files`.
## Remplacer un costume

Pour un usage plus domaine, utiliser `costume.replace`:

```ts
const result = costume.replace({
  characterId: "whitebeard",
  slot: "default",
  textures: [
    {
      part: "hair",
      usage: "albedo",
      payload: "newgate_hair.g1t",
    },
  ],
});

log.info({ message: `costume accepted=${result.accepted}` });
```

Quand le mapping costume n'est pas assez precis, garder l'echappatoire exacte:

```ts
costume.replace({
  characterId: "big_mom",
  slot: "default",
  files: {
    "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t": "hair.g1t",
  },
});
```


### Helper local `replaceCostumes`

Tant que le SDK genere expose des contrats en namespaces, un mod peut se donner une ergonomie objet sans deplacer la verite hors des contrats:

```ts
function replaceCostumes(character, slot, patch) {
  return costume.replace({
    characterId: character.id,
    slot,
    ...patch,
  });
}

const whitebeard = character.find("whitebeard").character;

if (whitebeard) {
  replaceCostumes(whitebeard, "default", {
    textures: [{ part: "hair", usage: "albedo", payload: "newgate_hair.g1t" }],
  });
}
```

L'objectif API a terme est de rendre cette forme native, par exemple `whitebeard.replaceCostumes(...)`, mais aujourd'hui le contrat stable reste `costume.replace(...)`.

Un template plus complet existe dans `examples/typescript/big_mom_costume_patch/`. Il n'est pas packagé par défaut pour éviter d'installer un faux patch costume dans le jeu. Il est testé hors jeu avec des payloads factices. Si une partie du batch `costume.replace` est invalide, LTSDK refuse le batch avant d'enregistrer des remplacements RDB partiels.

## Mods legacy loose et zip

Les anciens mods loose sans `mod.toml` peuvent aussi etre charges: discovery genere un script interne qui appelle `rdb.replace` pour les fichiers connus. Les fichiers legacy nommes par hash, par exemple `0x26bc2a3d.g1t`, sont supportes par defaut: LTSDK resolve le hash via le catalogue RDB et genere un `target` lisible dans le TS. Les `.zip` sont traites par discovery aussi. Si le zip contient un `mod.toml`, il est depack dans le cache puis charge comme projet TS normal; ses payloads sont resolus depuis ce cache. Si le zip est legacy, un TS legacy peut etre genere, puis le `.zip` original est repack avec ce TS. Discovery ne produit pas de copie `.ltsdk.zip` durable et ne garde pas de copie durable des fichiers modeles/textures dans `.ltsdk-cache/discovery`: `rdb.replace` lit les payloads legacy depuis le zip original quand necessaire. Si le TS genere est deja present et identique, discovery ne reecrit pas le zip; s'il est invalide ou obsolete, il est remplace en preservant les autres fichiers du zip. Un fichier `.zip` contenu dans le mod reste un payload normal apres depack, ce n'est pas une copie package. `rdb` ne depack/repack pas les zips; pour un zip legacy, le contrat peut lire le payload depuis le zip original via une source memoire. Le statut legacy expose le nombre de remplacements RDB acceptes; un fichier detecte mais refuse, par exemple payload vide, ne compte pas comme remplacement applique.


## Effets FX

`fx.add` active un effet OPPW4 avec un nom choisi par le mod. Le nom sert de handle stable pour pouvoir le remplacer ou le couper plus tard avec `fx.clear`. `effectId` est l'id numerique de l'effet; `force` demande au backend de forcer cet id sur le hook FX.

```ts
player.onCharacterChanged(character => {
  if (character.id === "zoro") {
    fx.add("aura_zoro", {
      effectId: 2830,
      force: true,
      timing: {
        speed: 0.6,
        loopStart: 0.1,
        loopEnd: 1.9,
      },
    });
  } else {
    fx.clear("aura_zoro");
  }
});
```

Ici `aura_zoro` n'est pas un type special: c'est juste le nom donne par le mod a cet effet actif. La logique de ciblage reste dans le script TypeScript, par exemple via `player.onCharacterChanged`, et le contrat FX reste simple: ajouter ou clear un effet nomme.

## Lire le joueur courant

```ts
const current = player.current({}).current;

log.info({
  message: `slot=${current.slot} character=${current.character?.id ?? "unknown"}`,
});
```

`player.current` utilise le provider runtime donne par le loader quand il existe. Sans provider, `character` vaut `null`.

## Ecouter les callbacks dans un mod charge en jeu

La forme modder propre utilise les helpers generes:

```ts
player.onCharacterChanged(event => {
  log.info({ message: `current=${event.currentCharacterId}` });
});

game.onTick(event => {
  if (event.frame % 60 === 0) {
    log.info({ message: `frame=${event.frame}` });
  }
});
```

Les helpers appellent le contexte evenementiel de `RustTS`. La forme basse niveau `ctx.on("player.characterChanged", ...)` reste disponible si un mod veut parler directement au contexte.

## Logs

Les logs LTSDK sont ecrits pres de la DLL:

```text
OPPW4/plugins/sdk/ltsdk2.log
```

Lignes utiles a chercher:

```text
load mods done
moveset.replace accepted
linkdata replace registered
linkdata virtual open file=LINKDATA_A.BIN
effect registered`r`neffect runtime hook installed
```

`linkdata virtual open` confirme que le jeu a ouvert l'archive et que LTSDK sert la version reconstruite.


