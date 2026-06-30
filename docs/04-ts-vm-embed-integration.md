# 04 - Intégration `ts-vm-embed`

LTSDK-2.0 utilisera `ts-vm-embed` comme moteur de scripting et génération SDK.

## Dépendance future

Au début, la dépendance est locale et le chemin doit être adapté à chaque checkout:

```toml
ts_embed_vm = { path = "<path-to-ts-vm-embed>", features = ["derive"] }
serde = { version = "1", features = ["derive"] }
```

Ces fichiers sont générés à la demande par `write_sdk_files(...)` et ne sont pas committés par défaut.

## Ce que `ts-vm-embed` fournit

### `TsVm`

`TsVm` possède le cycle de vie des scripts:

- compilation TypeScript
- cache disque
- exécution QuickJS
- chargement de scripts/projets
- appels de fonctions exportées
- émission de callbacks

### Registry host

Le registry reçoit les contrats LTSDK:

```rust
vm.registry()
    .typed_function::<CharacterFind>()?
    .typed_function::<MovesetReplace>()?
    .typed_callback::<PlayerCharacterChanged>()?;
```

### `typed_function`

À utiliser pour les fonctions host OPPW4.

Exemple cible:

```rust
#[derive(Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
struct CharacterFindInput {
    id: String,
}

#[derive(Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
struct CharacterFindOutput {
    id: String,
    display_name: String,
    moveset_linkdata_entry: Option<u32>,
}

struct CharacterFind;
```

Le contrat générera côté TypeScript:

```ts
const zoro = character.find({ id: "zoro" });
```

### `typed_callback`

À utiliser pour les events host vers scripts.

Exemple cible:

```rust
#[derive(Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
struct PlayerCharacterChangedPayload {
    previous_character_id: Option<String>,
    current_character_id: Option<String>,
}

struct PlayerCharacterChanged;
```

Le contrat générera côté TypeScript:

```ts
player.onCharacterChanged(event => {
  log.info(`current=${event.currentCharacterId ?? "none"}`);
});
```

### `write_sdk_files`

LTSDK-2.0 utilisera cette API pour écrire les artefacts TypeScript:

```rust
vm.registry().write_sdk_files("generated")?;
```

Sorties attendues:

```text
generated/tsvm.d.ts
generated/tsvm.sdk.ts
```

## Formes TypeScript cibles

### Fonctions

```ts
const zoro = character.find({ id: "zoro" });
const allCharacters = character.list({ playableOnly: true });

moveset.replace({
  characterId: "zoro",
  payload: "zoro.bin",
});
```

### Callbacks

```ts
player.onCharacterChanged(event => {
  log.info(`current=${event.currentCharacterId ?? "none"}`);
});

game.onTick(event => {
  if (event.frame % 60 === 0) {
    log.info(`second=${event.frame / 60}`);
  }
});

combat.onHit(event => {
  if (event.damage > 1000) {
    log.info("big hit");
  }
});
```

### Bas niveau toujours disponible

Même si LTSDK préfère les aliases ergonomiques, le bas niveau reste utile:

```ts
ctx.on("player.characterChanged", event => {
  log.info(event.currentCharacterId ?? "none");
});
```

## Règles d'intégration

- Ne pas contourner le registry de `ts-vm-embed`.
- Ne pas générer un SDK TypeScript maison.
- Ne pas recréer un bridge QuickJS dans LTSDK-2.0.
- Les contrats LTSDK doivent être Rust-first.
- Les noms de contrats deviennent de l'API publique, donc ils doivent rester stables.

