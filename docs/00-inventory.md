# 00 - Inventaire

Ce document fixe les sources de vérité inspectées avant d'écrire LTSDK-2.0.

LTSDK-2.0 ne part pas du code existant. Les anciens projets servent de documentation vivante, de banque d'idées et de source de données, mais le nouveau dossier doit rester propre.

## Sources inspectées

### `C:\Users\Osef\Documents\Codex\oppw4-sdk-split\oppw4-sdk`

Ancien workspace expérimental OPPW4 SDK.

À récupérer:

- `oppw4-data`: snapshot local versionné des données OPPW4.
- `resources/character_bank`: banque de personnages, index générés et metadata utiles.
- exemples JS sous `examples/js`, surtout les vrais usages modder.
- idée registry-first: les domaines exposent des fonctions déclarées, pas des globals bricolés.
- format `mod.toml` comme base de packaging mod.
- docs reverse engineering et notes de domaine quand elles décrivent une connaissance OPPW4 stable.

Inspiration seulement:

- `apps/sdkt`: idée d'un outil de check/package/watch, mais pas sa structure complète.
- `bridges/js-analyzer`: idée d'analyse statique des mods, mais pas à porter maintenant.
- `sdk/plugins/*`: vocabulaire des services officiels, mais pas le modèle plugin entier.

À jeter/remplacer:

- bridge QuickJS maison.
- schema system maison.
- JS runtime/analyzer trop couplés à l'ancien registre.
- workspace trop large.
- séparation `bridges/core`, `bridges/js`, `sdk/plugins` telle quelle.

### `C:\Users\Osef\Documents\Codex\oppw4-sdk-split\LTSDK`

Ancien essai de SDK monolithique `sdk.dll`.

À récupérer:

- idée produit: `sdk.dll` monolithique chargé par le modloader.
- boot path: `modloader -> sdk.dll -> kernel`.
- séparation mentale entre services domaine, runtime, memory/hook low-level.
- domaines utiles: character, costume, moveset, player, rank, rewards, mission, difficulty.
- principe que les builtins internes ne nécessitent pas d'ABI plugin externe.

Inspiration seulement:

- système de builtins internes.
- ordre explicite de montage.
- services de snapshot.
- service registry interne.

À jeter/remplacer:

- trop de crates.
- registry interne trop abstrait pour la V0.
- VM engine interne.
- descriptors/macros maison si `ts-vm-embed` couvre le besoin.
- runtime service catalog complet.

### `D:\ts-vm-embed`

Moteur TypeScript embarqué à utiliser comme dépendance.

À utiliser directement:

- `TsVm` pour exécuter les scripts TypeScript.
- `typed_function` pour enregistrer des fonctions host typées.
- `typed_callback` pour enregistrer des callbacks host typés.
- `TsSchema` pour produire le modèle TypeScript depuis les structs Rust.
- `write_sdk_files` pour produire `tsvm.d.ts` et `tsvm.sdk.ts`.
- callbacks générés `domain.onEvent(...)`, par exemple `combat.onHit(...)`.

À ne pas recopier:

- architecture interne du moteur.
- registry interne bas niveau.
- runner/cache/compiler.

## Conclusion

LTSDK-2.0 doit être un SDK métier OPPW4 au-dessus de `ts-vm-embed`, pas un nouveau moteur de scripting. La première implémentation devra être petite et prouvée par quelques contrats réels.
