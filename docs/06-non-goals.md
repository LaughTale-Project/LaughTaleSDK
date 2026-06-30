# 06 - Non-goals

Ce document protège LTSDK-2.0 contre le retour de la complexité trop tôt.

## Pas de nouveau VM

LTSDK-2.0 ne doit pas réimplémenter:

- compiler TypeScript
- runtime QuickJS
- module loader
- bridge host JS
- event bus JS
- générateur SDK TypeScript

Tout cela appartient à `ts-vm-embed`.

## Pas de Docusaurus maintenant

La documentation peut être structurée proprement, mais on ne crée pas de site docs pour la phase 0.

À faire plus tard seulement si utile:

- Docusaurus
- sidebar
- versioning docs
- pages publiques

## Pas de CI maintenant

La première passe ne crée pas:

- GitHub Actions
- pipeline Windows/Linux
- scripts de release
- badges

Les commandes de validation viendront quand un vrai workspace existera.

## Pas de plugin ABI externe maintenant

La V0 ne doit pas charger de plugins Rust tiers.

À éviter:

- ABI stable externe
- plugin host complet
- DLL plugin discovery
- capability negotiation avancée

Le premier produit doit se concentrer sur scripts TypeScript via `ts-vm-embed`.

## Pas de port complet de l'ancien LTSDK

On ne porte pas l'ancien workspace crate par crate.

À éviter:

- `builtin/*` en masse
- `runtime-services` complet
- `runtime-contracts` complet
- `kernel` complexe
- macro descriptors maison

On récupère les idées, pas la structure.

## Pas de low-level hooks/memory patches dans la première passe

Les hooks, patches, memory profiles et rollback sont importants pour le futur, mais ils ne doivent pas bloquer la première verticale de scripting.

À reporter:

- hook planning
- hook installation
- rollback bytes
- memory probe réel
- patch catalog
- profile-gated patch sets

La première verticale doit rester:

```text
contrats OPPW4 simples -> ts-vm-embed -> SDK TypeScript -> scripts modder
```

## Pas d'analyzer complet maintenant

L'ancien `sdkt check` est intéressant, mais il doit venir après les premiers contrats.

À reporter:

- analyse statique complète des imports
- diagnostics assets avancés
- packaging strict
- watch mode
- LSP

## Pas de données parfaites avant usage

LTSDK-2.0 ne doit pas attendre une base OPPW4 parfaite pour commencer.

On peut démarrer avec:

- quelques personnages connus
- quelques champs stables
- un moveset replacement plan safe
- fixtures testables

Les données seront durcies au fil des contrats réels.

## Frontière après la première implémentation

Le boot hors jeu est maintenant autorisé et implémenté: `oppw4_sdk_core_initialize` scanne `game_root/mods/<mod_id>/mod.toml` pour le layout OPPW4 actuel, et `ltsdk_core_initialize` reste disponible pour les tests/dev autour de `plugin_root`.

Depuis la première validation en jeu, `plugins/sdk/sdk.dll` est aussi packagé/installé au bon endroit et chargé par OPPW4. La frontière restante n'est plus le chargement de base, mais la validation progressive des contrats domaine en conditions réelles:

- tester `rdb.replace` / `costume.replace` avec un vrai mod costume;
- vérifier davantage d'événements jeu réels pour les callbacks LTSDK;
- garder l'installation simple `plugins/sdk/sdk.dll` + `mods/` tant que le loader actuel le demande.

