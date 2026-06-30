# 05 - Premiers contrats

Ce document liste les premiers contrats. Une première passe est maintenant implémentée dans `src/contracts/`; elle reste volontairement simple et testable.

## Priorité 1

### `log.info`

But: permettre aux scripts d'écrire dans les logs LTSDK.

Input cible:

```rust
struct LogInfoInput {
    message: String,
}
```

Output cible:

```rust
struct LogInfoOutput {
    accepted: bool,
}
```

Source probable:

- logger LTSDK futur
- ancien usage `oppw4.trace(...)`

Priorité: très haute, car tous les exemples en auront besoin.

### `character.find`

But: retrouver un personnage OPPW4 par id/alias.

Input cible:

```rust
struct CharacterFindInput {
    id: String,
}
```

Output cible:

```rust
struct CharacterFindOutput {
    id: String,
    display_name: String,
    playable_id: Option<u32>,
    runtime_id: Option<u32>,
    model_id: Option<u32>,
    moveset_linkdata_entry: Option<u32>,
}
```

Source probable:

- `oppw4-sdk/oppw4-data/characters`
- `oppw4-sdk/resources/character_bank/generated`
- index `by_alias`, `by_runtime_id`, `by_moveset_entry`

Priorité: très haute, car c'est le premier domaine modder naturel.

### `character.list`

But: lister les personnages selon un filtre simple.

Input cible:

```rust
struct CharacterListInput {
    playable_only: bool,
}
```

Output cible:

```rust
struct CharacterListOutput {
    characters: Vec<CharacterSummary>,
}
```

Source probable:

- mêmes sources que `character.find`

Priorité: haute.

### `costume.list`

But: explorer les costumes connus d'un personnage avant de planifier un remplacement.

Input actuel:

```rust
struct CostumeListInput {
    character_id: String,
    slot: Option<String>,
}
```

Output actuel:

```rust
struct CostumeListOutput {
    character_id: String,
    costumes: Vec<CostumeInfo>,
    reason: Option<String>,
}
```

Source actuelle:

- `oppw4-data/costumes.generated.json`

Priorité: haute pour l'ergonomie modder costume, car ce contrat rend les slots/assets/textures inspectables depuis TS avant `costume.replace`.

## Priorité 2

### `moveset.replace`

But: planifier/remplacer un moveset pour un personnage.

Input cible:

```rust
struct MovesetReplaceInput {
    character_id: String,
    payload: String,
}
```

Output cible:

```rust
struct MovesetReplaceOutput {
    planned: bool,
    character_id: String,
    payload: String,
    linkdata_entry: Option<u32>,
}
```

Source probable:

- anciens exemples `moveset_registry_mods`
- ancien service `LTSDK/crates/services/moveset`
- metadata moveset dans `oppw4-data`

Priorité: haute, mais doit rester safe: vérifier chemins relatifs, pas de `..`, pas de chemin absolu.

### `player.current`

But: obtenir le personnage actuellement contrôlé ou connu.

Input cible:

```rust
struct PlayerCurrentInput;
```

Output cible:

```rust
struct PlayerCurrentOutput {
    current_character_id: Option<String>,
    active_character_ids: Vec<String>,
}
```

Source probable:

- ancien `LTSDK/crates/services/player`
- snapshot fixture au début
- lecture mémoire réelle plus tard

Priorité: moyenne-haute.

### `player.characterChanged` callback

But: notifier les scripts quand le joueur change de personnage actif.

Payload cible:

```rust
struct PlayerCharacterChangedPayload {
    previous_character_id: Option<String>,
    current_character_id: Option<String>,
    active_character_ids: Vec<String>,
}
```

Forme TS attendue:

```ts
player.onCharacterChanged(event => {
  log.info(`current=${event.currentCharacterId ?? "none"}`);
});
```

Source probable:

- ancien exemple `player_event`
- ancien `LTSDK/crates/services/player`

Priorité: moyenne-haute.

## Priorité 3

### `game.tick` callback

But: prouver un event périodique simple pour scripts résidents.

Payload cible:

```rust
struct GameTickPayload {
    frame: u64,
    delta_ms: f32,
}
```

Forme TS attendue:

```ts
game.onTick(event => {
  if (event.frame % 60 === 0) {
    log.info(`frame=${event.frame}`);
  }
});
```

Source probable:

- runtime LTSDK futur
- faux ticker en test avant intégration jeu réelle

Priorité: moyenne.

## Ordre recommandé

1. `log.info`
2. `character.find`
3. `character.list`
4. `moveset.replace`
5. `player.current`
6. `player.characterChanged`
7. `game.tick`

Cet ordre permet de prouver rapidement:

```text
data -> fonction host -> SDK généré -> script TS -> logs
```

puis:

```text
event host -> callback typed -> domain.onEvent(...) TS
```

## Statut première passe

Implémenté dans la crate ltsdk:

- `log.info`
- `character.find`
- `character.list`
- `moveset.replace`
- `player.current`
- `player.characterChanged` -> SDK TS `player.onCharacterChanged(...)`
- `game.tick` -> SDK TS `game.onTick(...)`

Validation actuelle: cargo test.


