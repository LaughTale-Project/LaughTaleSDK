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

Le boot hors jeu est maintenant autorisé et implémenté: `ltsdk_core_initialize` peut scanner `plugin_root/mods/<mod_id>/mod.toml` et charger chaque `main.ts` dans `TsVm`.

Cela ne veut pas encore dire que le jeu charge `sdk.dll`. La frontière restante est l'intégration loader/OPPW4 réelle:

- copier/packager `sdk.dll` au bon endroit;
- vérifier l'appel réel `modloader -> ltsdk_core_initialize`;
- vérifier que le vrai loader passe le bon `plugin_root` contenant `mods/`;
- connecter les vrais événements jeu aux callbacks LTSDK.

