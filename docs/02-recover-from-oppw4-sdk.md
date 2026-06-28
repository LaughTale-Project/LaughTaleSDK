# 02 - Récupérer depuis `oppw4-sdk`

Ancien dossier source:

```text
C:\Users\Osef\Documents\Codex\oppw4-sdk-split\oppw4-sdk
```

Ce projet contient beaucoup de valeur, mais pas sous une forme à reprendre directement.

## À récupérer

### Données OPPW4

Sources utiles:

- `oppw4-data/`
- `resources/character_bank/`
- `resources/character_bank/generated/`
- `resources/character_bank/generated/indexes/`
- metadata moveset dans les personnages et exemples

Ces données doivent alimenter le futur `ltsdk-data`.

### Exemples JS réels

Sources utiles:

- `examples/js/player_event/`
- `examples/js/whitebeard_moveset_registry/`
- `examples/js/moveset_registry_mods/`

Ces exemples montrent les besoins modder réels:

- trouver un personnage
- remplacer un moveset
- écouter un changement de joueur/personnage
- tracer un résultat
- charger un mod depuis `mod.toml`

Ils doivent inspirer les premiers contrats LTSDK-2.0.

### Idée registry-first

À garder:

- l'API publique doit venir de contrats déclarés
- les domaines doivent être explicites: `character`, `moveset`, `player`, etc.
- les scripts ne doivent pas dépendre de globals ad hoc

À traduire via `ts-vm-embed`:

- `HostFunction` pour les fonctions
- `HostCallback` pour les events
- `TsSchema` pour les types
- SDK TypeScript généré pour l'ergonomie

### `mod.toml`

Le format `mod.toml` est utile comme point d'entrée mod.

À garder comme principe:

```toml
[mod]
id = "whitebeard_moveset"
name = "Whitebeard Moveset"

[entry]
file = "main.ts"
```

Les anciens `[uses] plugins = [...]` peuvent rester une inspiration, mais LTSDK-2.0 ne doit pas réintroduire un système de plugins complexe au départ.

## À jeter ou remplacer

### Bridge QuickJS maison

À remplacer par `ts-vm-embed`.

Raison:

- `ts-vm-embed` possède déjà le pipeline TypeScript -> JS -> QuickJS.
- `ts-vm-embed` possède déjà les callbacks, le registry et la génération SDK.
- maintenir un second bridge serait une dette immédiate.

### Schema system maison

À remplacer par `TsSchema`.

Les types OPPW4 doivent être des structs Rust avec derive:

```rust
#[derive(Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
struct CharacterFindInput {
    id: String,
}
```

### Analyzer trop couplé

L'idée d'un `sdkt check` est bonne, mais pas en phase 1.

À reporter:

- analyse statique complète
- diagnostics riches
- packaging strict
- watch mode

### Workspace trop large

L'ancien workspace mélange:

- runtime
- bridge
- analyzer
- plugin host
- tools
- data
- examples
- low-level hooks

LTSDK-2.0 doit d'abord construire une verticale mince.

## À réécrire via `ts-vm-embed`

### `character.find(...)`

Ancien style:

```js
const whitebeard = character.find("newgate");
```

Cible LTSDK-2.0:

```ts
const whitebeard = character.find({ id: "newgate" });
```

### `moveset.replace(...)`

Ancien style observé:

```js
const result = whitebeard.replace_movesets("whitebeard_moveset.bin");
```

Cible LTSDK-2.0:

```ts
moveset.replace({ characterId: "newgate", payload: "whitebeard_moveset.bin" });
```

### `player` snapshots/events

Ancien style:

```js
player.on_character_changed(ctx => {
  oppw4.trace(`current=${ctx.current_character?.id ?? "none"}`);
});
```

Cible LTSDK-2.0:

```ts
player.onCharacterChanged(event => {
  log.info(`current=${event.currentCharacterId ?? "none"}`);
});
```

### Logs/traces

Ancien style:

```js
oppw4.trace("message");
```

Cible LTSDK-2.0:

```ts
log.info({ message: "message" });
```

ou, si le SDK généré supporte une entrée simple:

```ts
log.info("message");
```

La première version devra choisir une forme stable avant implémentation.
