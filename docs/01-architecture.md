# 01 - Architecture cible

LTSDK-2.0 doit commencer léger. L'objectif n'est pas de reconstruire l'ancien workspace, mais de poser une architecture que l'on peut comprendre en une passe.

## Règle de forme

LTSDK-2.0 doit être contract-first. Dans sa forme idéale, le projet contient surtout des contrats OPPW4, des types métier et de très petits adaptateurs vers les données/le jeu.

Le runtime LTSDK ne doit pas devenir un second framework. Il sert seulement à créer/configurer `TsVm`, enregistrer les contrats et brancher les données OPPW4 nécessaires aux handlers.

À chaque ajout, la question de décision est: est-ce un contrat ou une donnée OPPW4 ? Si oui, cela peut vivre dans LTSDK-2.0. Est-ce une mécanique générique de VM, registry, callback, SDK TS ou module loading ? Si oui, cela doit rester dans `ts-vm-embed`.

## Forme actuelle

La première implémentation utilise une seule crate Rust:

```text
LTSDK-2.0/
  Cargo.toml
  src/
    contracts/      # contrats OPPW4 HostFunction/HostCallback
    data/           # mini données OPPW4 utiles aux contrats de départ
    runtime/        # wrapper fin qui crée TsVm et enregistre les contrats
  examples/
    typescript/     # exemples modder et mod.toml
  tests/            # vérifie contracts + génération SDK + callbacks + boot mod.toml
  docs/             # décisions et guides
```

Ce choix est volontaire: LTSDK-2.0 ne démarre pas avec une forêt de crates. Si le projet grossit vraiment, on pourra extraire plus tard `ltsdk-contracts`, `ltsdk-data` ou `ltsdk-runtime`, mais seulement quand une séparation apporte une vraie valeur.

## Rôles

### `runtime/` actuel

Responsabilités:

- créer un `TsVm`
- configurer cache, validation et options runtime
- enregistrer tous les contrats LTSDK dans le registry
- écrire les fichiers SDK générés
- découvrir `mods/<mod_id>/mod.toml` et les `.zip` sous `game_root/mods/` pour le boot OPPW4 actuel
- depack les `.zip` dans le cache discovery
- charger les scripts/mods validés depuis `mod.toml`

Il dépend de `ts-vm-embed`.

### `contracts/` actuel

Responsabilités:

- contenir les structs `Input`, `Output` et `Payload`
- dériver `TsSchema`
- implémenter `HostFunction` et `HostCallback`
- exposer une fonction du style `register_ltsdk_contracts(vm.registry())`

Exemples de contrats:

- `character.find`
- `character.list`
- `moveset.replace`
- `player.current`
- `player.characterChanged`
- `game.tick`

### `data/` actuel

Responsabilités:

- charger les données OPPW4 propres
- fournir des accès stables aux personnages, costumes, movesets et missions
- cacher les détails des anciens fichiers JSON
- exposer des types Rust simples consommables par les contrats

### `generated/` futur

Contiendra les artefacts produits par `ts-vm-embed`:

- `tsvm.d.ts`
- `tsvm.sdk.ts`

Ces fichiers sont produits à la demande par `LtsdkRuntime::write_sdk_files(...)` ou directement via le registry `ts-vm-embed`. Ils ne sont pas committés par défaut.

## Dépendance `ts-vm-embed`

LTSDK-2.0 utilisera `ts-vm-embed` comme dépendance locale au début:

```toml
ts_embed_vm = { path = "<path-to-ts-vm-embed>", features = ["derive"] }
```

Tant que `ts-vm-embed` n'est pas publié ou vendorizé, ce chemin reste un réglage local de développement. Ce choix évite de maintenir un deuxième moteur QuickJS/TypeScript. Toute la logique de VM, compilation TypeScript, registry, callbacks et génération SDK doit rester dans `ts-vm-embed`.

## Modèle de départ

Le départ doit rester monolithique et simple:

- une seule crate au départ
- pas de plugin ABI externe
- pas de service registry interne complexe
- pas de runtime engine maison
- contrats Rust explicites et testés

L'ancien `LTSDK` était trop fragmenté. LTSDK-2.0 doit d'abord prouver une boucle complète: contrat Rust -> SDK généré -> script TS -> appel/callback OPPW4.






