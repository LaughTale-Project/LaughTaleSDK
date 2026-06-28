# 03 - Récupérer depuis l'ancien `LTSDK`

Ancien dossier source:

```text
C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK
```

L'ancien LTSDK porte une bonne intuition produit, mais son implémentation est trop lourde pour servir de base directe.

## À récupérer

### `sdk.dll` monolithique

Bonne idée:

```text
modloader -> sdk.dll -> kernel
```

LTSDK-2.0 peut viser un produit final monolithique côté jeu. Les composants internes peuvent rester Rust, mais ils ne doivent pas imposer un ABI plugin complexe au début.

### Boot path clair

À garder comme modèle mental:

1. le modloader charge `sdk.dll`
2. `sdk.dll` initialise les chemins et la config
3. LTSDK monte ses contrats host
4. LTSDK charge les mods TypeScript
5. les scripts appellent les fonctions host et reçoivent les callbacks

### Séparation domaines vs runtime

Bonne idée à conserver:

- les domaines OPPW4 restent des services métier
- le runtime de scripting reste une couche séparée
- la mémoire/hooks restent plus bas niveau et ne doivent pas polluer l'API modder

### Services utiles

Domaines à récupérer conceptuellement:

- `character`
- `costume`
- `moveset`
- `player`
- `rank`
- `rewards`
- `mission`
- `difficulty`

Ces domaines peuvent devenir des contrats `ts-vm-embed` au lieu d'un service registry interne lourd.

## À jeter

### Trop de crates builtin

L'ancien LTSDK découpe beaucoup trop tôt:

- `builtin/bootstrap`
- `builtin/bridge/*`
- `builtin/events/*`
- `builtin/hook/*`
- `builtin/memory/*`
- `builtin/registry`
- `builtin/snapshot`
- `builtin/vm/*`

LTSDK-2.0 doit démarrer avec moins de frontières.

### Registry interne trop abstrait

Le registry utile pour les scripts existe déjà dans `ts-vm-embed`.

À éviter en V0:

- runtime registry générique maison
- declarations maison
- bridge invoke maison
- provider catalog complexe

### VM engine interne

À remplacer par `ts-vm-embed`.

LTSDK-2.0 ne doit pas contenir:

- QuickJS engine maison
- module loader maison
- event dispatch JS maison
- SDK TS generator maison

### Macros/descriptors maison

À ne pas porter si `TsSchema` suffit.

Les contrats doivent commencer explicitement:

```rust
impl HostContract for CharacterFind { ... }
impl HostFunction for CharacterFind { ... }
```

On ajoutera une macro LTSDK seulement si plusieurs vrais contrats rendent le boilerplate pénible.

## À simplifier

### Pas d'ABI plugin externe au début

Le premier LTSDK-2.0 n'a pas besoin de charger des plugins Rust tiers.

Priorité:

- scripts TypeScript
- contrats host OPPW4
- data propre
- callbacks jeu

### Pas de runtime service catalog complexe

Les services peuvent exister comme structs Rust simples, injectées dans les contrats.

Exemple mental:

```text
CharacterData -> CharacterFind HostFunction -> character.find(...) TS
```

Pas besoin d'un catalog de providers tant qu'on n'a pas plusieurs implémentations réelles.

### Pas de low-level hooks/memory patches dans la première verticale

Les hooks et patches restent importants, mais ils ne doivent pas bloquer la première API de scripting.

La première verticale doit prouver:

```text
data OPPW4 -> contrat Rust -> SDK TS généré -> script modder
```
