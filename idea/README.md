# CT ideas

Les fichiers `.CT` sont des tables Cheat Engine qui regroupent parfois plusieurs mods dans
`<CheatEntries>`. Les groupes répétés ne sont donc pas forcément des doublons accidentels :
ils correspondent souvent à une variante de build, un mode multijoueur ou un ensemble de
correctifs activés ensemble.

## Priorités intéressantes pour des mods TypeScript

| Idée | Fichier(s) | Intérêt | Remarque |
| --- | --- | --- | --- |
| Dialogue speed | `OPPW4FastDialoguePublic.CT`, `OPPW4_Various_Mods*.CT` | Élevé | API `dialogue.speed({ speed })`; le tableau contient une ancienne et une nouvelle variante d’offsets. |
| Special Move Cutscene Skip | `OPPW4_SpecialMoveCameraSkip.CT`, `OPPW4_Various_Mods*.CT` | Élevé | Patch autonome, bon candidat pour `cutscene.skipSpecialMove()`. |
| FPS configurable | `FPS_Unlocker.CT` | Élevé | API `fps.set({ fps: 144 })` ajoutée ; à tester avec le rendu et le timing du jeu. |
| Free camera | `OPPW4_Various_Mods_Free_Cam_Edition.CT` | Élevé mais complexe | Plusieurs hooks, axes X/Y/Z et gestion caméra ; à isoler dans une API dédiée. |
| Growth / Berries | `OPPW4_Various_Mods*.CT` | Moyen | QoL intéressant, mais dépend de l’écran d’amélioration et de plusieurs patches. |
| Soul Map booster | `OPPW4_Various_Mods_Free_Cam_Edition.CT` | Moyen | Nécessite un “dummy” et ne couvre pas exactement les mêmes données que Growth Map. |
| Haki permanent | `OPPW4_Various_Mods*.CT` | Moyen | Très spécifique aux personnages et à l’état de mission. |
| Koby character override | `OPPW4_Various_Mods_Free_Cam_Edition.CT` | Nightly | Le `Character Changer` est distinct du `Tier Changer`; aucun patch direct du nombre de récompenses n’a été identifié. |

## Correctifs à garder séparés

`Pica Fix`, `Gate Timer Fix`, `Dim Fix`, les timers de portes, `Ice Breaker 3-3`, `Cutscene
Skip` et `Fade Skip` sont plutôt des correctifs par mission ou par scène. Ils peuvent être
portés plus tard, mais ne devraient pas être mélangés dans une API générale de dialogue.

`Character Usage Dumper`, `Resolution Dumper` et les entrées `Character ID Register` servent
surtout à la recherche/debug. Les entrées de personnages, de Koby et de free camera dans la
table “Free Cam Edition” sont des sous-mods regroupés dans le même fichier, pas une seule
fonctionnalité cohérente.

Les deux blocs Fast Dialogue de `OPPW4FastDialoguePublic.CT` sont aussi des variantes
solo/multijoueur du même ensemble ; il ne faut pas les activer simultanément.
