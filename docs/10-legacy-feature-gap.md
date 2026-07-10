# 10 - Fonctionnalités intéressantes encore absentes

Ce document compare `LaughTaleSDK` aux anciens projets présents dans le dossier
parent, principalement `oppw4-sdk` et `lt-sdk`. Il sert de backlog métier : les
anciens projets sont des sources de connaissance et de preuves runtime, pas des
bases d'architecture à recopier.

## Point de départ actuel

`LaughTaleSDK` expose déjà les contrats suivants :

- `log.info`
- `character.find` et `character.list`
- `costume.list` et `costume.replace`
- `moveset.replace`
- `rdb.replace`
- `payload.read`
- `fx.add`, `fx.clear`, `fx.setAura` et `fx.disableAura`
- `player.current` et `player.onCharacterChanged`
- `game.onTick`

Les remplacements LINKDATA, RDB et FX sont donc déjà en cours de récupération.
Le plus gros manque fonctionnel se trouve autour de la mission : difficulté,
rang, écran de résultat et récompenses.

Depuis la première rédaction de cet inventaire, une verticale initiale est
implémentée : `mission.current`, `mission.onStart`, `mission.onEnd` et un
`RankCounter` capable de remplacer le grade `count`. Son API et ses limites sont
décrites dans `docs/11-mission-rank-counter.md`. Les éléments ci-dessous restent
le backlog lorsqu'ils dépassent cette première verticale.

## Comment lire les priorités

- **P0** : verticale déjà étudiée ou partiellement prouvée, très forte valeur
  modder, à récupérer en premier.
- **P1** : fonctionnalité utile dont les fondations existent, mais qui demande
  encore une passe de reverse engineering ou de design.
- **P2** : outil avancé, diagnostic ou confort à ajouter après stabilisation du
  runtime métier.
- **Archive** : idée à conserver dans la documentation, sans la mettre dans
  l'API publique maintenant.

Le niveau de confiance distingue aussi les faits :

- **confirmé** : comportement observé ou patch testé dans l'ancien SDK ;
- **partiel** : hook ou données présents, mais champs encore incomplets ;
- **piste** : idée issue de probes, de Ghidra ou d'une ancienne Cheat Table.

## P0 - Verticale mission, difficulté, rang et rewards

### 1. Catalogue de missions

**Manque actuel :** aucun contrat `mission.find`, `mission.list` ou
`mission.current`, et `oppw4-data/` ne contient que les données costume et le
catalogue RDB.

**À récupérer :** `oppw4-sdk/ltsdk-data` contient un format data-only propre :

- identité, alias, id runtime et modes d'une mission ;
- observations par difficulté ;
- conditions de rang ;
- rewards ;
- preuves séparées dans `evidence.md` ;
- schémas JSON et index généré reproductible.

Deux missions sont réellement renseignées (`mission_0035` et `mission_0077`).
Ce n'est pas un catalogue complet, mais le format et les outils de validation
sont réutilisables.

Le plan de confirmation des IDs runtime, les logs attendus et le passage vers
des identifiants canoniques sont détaillés dans
`docs/12-mission-runtime-ids.md`.

**API cible :**

```ts
mission.find({ id: "mission_0035" });
mission.find({ runtimeId: 35 });
mission.list({ mode: "free_log" });
mission.current();
```

**Priorité / confiance :** P0, confirmé pour la lecture des données, partiel
pour leur couverture.

### 2. Contexte runtime de mission

**Manque actuel :** `game.onTick` existe, mais il n'y a pas de snapshot métier
stable donnant mission, mode et phase courante.

**À récupérer :** les anciens probes ont identifié un bloc runtime cohérent :

- `mission_id` ;
- `mode_type` (`story`, `free_log`, `treasure_log`) ;
- `reward_mode` ;
- difficulté active ;
- état de résultat et contexte joueur.

Les offsets doivent rester dans une couche privée et être résolus/validés au
boot. Aucun offset ou pointeur ne doit apparaître dans les contrats TypeScript.

**API cible :** `mission.current()` et des callbacks comme
`mission.onStarted`, `mission.onResult` et `mission.onEnded` une fois les
transitions réellement confirmées.

**Priorité / confiance :** P0, partiel. Les champs sont observés, mais toutes les
transitions de cycle de vie ne sont pas encore prouvées.

### 3. Difficulté courante

**Manque actuel :** aucun domaine `difficulty`.

**À récupérer :** les quatre difficultés vanilla sont identifiées :

- `easy` (`0`) ;
- `normal` (`1`) ;
- `hard` (`2`) ;
- `super_hard` (`3`).

L'ancien runtime exposait un snapshot et un événement `difficulty.applied`
contenant mission, mode et difficulté. Il possédait aussi un probe périodique de
l'état et de la ligne de reward associée.

**API cible :**

```ts
difficulty.current();
difficulty.onChanged(ctx => {
  log.info({ message: `${ctx.missionId}:${ctx.difficulty}` });
});
```

Côté Rust, utiliser un enum fermé avec une variante `Unknown(u8)` plutôt qu'un
`String`. La sérialisation TypeScript peut rester ergonomique avec des clés
lisibles.

**Priorité / confiance :** P0, confirmé pour les ids et la lecture runtime.

### 4. Difficulty director

**Manque actuel :** impossible d'influencer la difficulté ou de construire un
mode dérivé.

**À récupérer :** l'ancien dataset documente un prototype `nightmare`. Point
important : il ne faut pas créer naïvement un id runtime `4`. Plusieurs chemins
du jeu bornent les ids à `0..=3` et rabattent une valeur supérieure sur Easy ou
la ligne zéro.

La première version sûre doit virtualiser une difficulté vanilla et superposer
des politiques explicites : stats ennemies, spawns, seuils de rang et rewards.

**API cible éventuelle :**

```ts
difficulty.definePreset({
  id: "nightmare",
  base: "easy",
  enemyHp: 2.0,
  enemyAttack: 1.5,
  rewardMultiplier: 2.0,
});
```

Cette API ne doit arriver qu'après les contrats séparés de combat, rang et
rewards. Le preset est un orchestrateur, pas un patch mémoire monolithique.

**Priorité / confiance :** P1 pour le director complet ; P0 pour exposer la
difficulté courante. Confiance partielle.

### 5. Résultat et rang de mission

**Manque actuel :** aucun `rank` ni événement de résultat.

**À récupérer :** l'ancien runtime produisait :

- rang final ;
- rang par nombre de K.O. ;
- rang par temps ;
- rang fusionné ;
- mission, mode et difficulté associés ;
- snapshot de l'état de résultat.

Les grades connus sont `D`, `C`, `B`, `A`, `S`, `S+`, avec conservation d'une
valeur inconnue. Le calcul global n'est pas un simple `min(count, time)` : les
notes Ghidra montrent une fusion pondérée par scores. Il ne faut donc pas porter
le `min` simplifié de `lt-sdk/crates/services/rank` comme vérité métier.

**API cible :**

```ts
rank.onResult(ctx => {
  log.info({ message: `${ctx.final} count=${ctx.count} time=${ctx.time}` });
});
```

**Priorité / confiance :** P0, confirmé pour les grades et l'événement de
résultat, partiel pour tous les détails du calcul.

### 6. Modification des règles de rang

**Manque actuel :** aucun moyen de rendre Easy classable en S/S+ ou de modifier
les seuils de temps/K.O.

**À récupérer :** deux capacités distinctes existaient :

- bypass confirmé des cinq branches qui plafonnent le rang en Easy ;
- lecture et patch ciblé des cinq seuils de rang d'une ligne donnée.

Le bypass Easy est beaucoup plus mûr que l'édition générique des seuils. Les
patches de seuils vérifiaient un préfixe attendu avant écriture, bonne règle de
sûreté à conserver.

**API cible :**

```ts
rank.setEasyRankable({ s: true, sPlus: true });
rank.overrideThresholds({ missionId: 35, count: [72000, 60000, 48000, 42000, 30000] });
```

L'override générique doit être transactionnel, versionné par build du jeu et
refuser tout état mémoire inattendu.

**Priorité / confiance :** P0 pour `setEasyRankable`, P1 pour les seuils.
Confiance confirmée puis partielle.

### 7. Lecture des rewards de fin de mission

**Manque actuel :** aucun domaine `rewards`.

**À récupérer :** l'ancien runtime distinguait :

- Berry ;
- points d'équipage ;
- médailles/matériaux avec `item_id`, quantité et drapeau `is_new` ;
- âmes, encore partiellement identifiées ;
- rangs ayant produit le reward.

Il exposait trois moments : snapshot du commit brut, événement métier consolidé
et détail des médailles. Pour la nouvelle API, un seul événement métier stable
est préférable ; les snapshots bruts appartiennent au diagnostic.

**API cible :**

```ts
rewards.onGranted(ctx => {
  log.info({ message: `berry=${ctx.berry} medals=${ctx.medals.length}` });
});
```

**Priorité / confiance :** P0. Berry et contexte de rang sont confirmés ;
médailles sont bien sondées ; âmes et certains points d'équipage restent
partiels.

### 8. Mutation des Berry

**Manque actuel :** aucune mutation de reward.

**À récupérer :** `mission.on_rewards` permettait
`ctx.rewards.berry.set_total(642)`. Le runtime appliquait la mutation une seule
fois dans le buffer de reward, puis corrigeait le solde de sauvegarde avec le
delta, borné entre `0` et `999_999_999`.

C'est la mutation reward la plus mûre de l'ancien projet. Elle doit rester liée
à la fenêtre de l'événement de reward, pas devenir une écriture arbitraire de la
sauvegarde.

**API cible :**

```ts
rewards.onCalculating(ctx => {
  ctx.berry.setTotal(ctx.berry.total * 2);
});
```

Le contexte doit collecter des mutations typées, les valider, puis les appliquer
après le callback. Plusieurs mods concurrents nécessitent une politique explicite
(ordre, composition ou conflit).

**Priorité / confiance :** P0, confirmé.

### 9. Reward director

**Manque actuel :** pas de multiplicateurs par difficulté/type de reward.

**À construire à partir des preuves existantes :** une couche de politique au-
dessus de l'événement de calcul, par exemple multiplicateurs distincts pour
Berry, médailles, âmes, points d'équipage et plus tard XP personnage.

**API cible éventuelle :**

```ts
rewards.scale({
  difficulty: {
    hard: { berry: 1.5, medals: 1.25 },
    super_hard: { berry: 2.0, souls: 1.5 },
  },
});
```

Ne pas reprendre les anciens cheats « unlimited ». Le contrat doit exprimer une
transformation bornée, déterministe et observable.

**Priorité / confiance :** P1. L'écriture Berry est confirmée ; les autres
catégories demandent encore l'identification de leurs slots d'écriture.

## P1 - Combat, ennemis et spawns

### 10. Enemy stats director

L'ancien `damage_formula_probe` hookait l'initialisation des stats d'acteur et de
foule. Il pouvait observer puis multiplier les champs HP et attaque quand
`write_stats` était explicitement activé.

**Ajout intéressant :** un contrat de scaling appliqué à la création des ennemis,
filtrable par mission, difficulté, type d'ennemi ou boss. Il constitue une des
briques nécessaires à une difficulté Nightmare.

**Précaution :** le nom historique `damage_formula_probe` est trompeur : ce code
agit surtout sur l'initialisation des stats, pas sur un événement de dégâts
générique. Ne pas promettre `combat.onDamage` à partir de cette seule preuve.

**Priorité / confiance :** P1, partiel.

### 11. Enemy spawn observer/director

Un hook de requête de spawn et plusieurs snapshots de tables de scaling existent.
Les anciennes sondes lisaient notamment mission, difficulté, contexte spécial,
poids de phases, cooldowns et champs de comportement.

**Ajouts intéressants :**

- `spawn.onEnemyRequested` en lecture seule pour commencer ;
- comptage des entités actives ;
- plus tard, multiplicateur de vagues, cooldown et composition des spawns.

Les noms exacts des tables sont encore partiellement hypothétiques. Les valeurs
brutes doivent rester accessibles seulement dans une API `diagnostics` marquée
expérimentale.

**Priorité / confiance :** P1 pour l'observation, Archive/P2 pour l'écriture tant
que les champs ne sont pas étiquetés.

### 12. Game/result snapshots cohérents

Les anciens services possédaient des snapshots séparés pour joueur, mission,
difficulté, rang, fixed data et résultat. L'idée est bonne si elle reste simple :
un snapshot immutable par événement évite qu'un callback lise trois états
provenant de frames différentes.

**Ajout intéressant :** inclure directement `mission`, `difficulty`, `player` et
`rank` dans le payload de résultat/reward, au lieu d'obliger le script à rappeler
plusieurs fonctions host.

**Priorité / confiance :** P1, confirmé comme besoin de design.

## P1 - Personnages, movesets et assets

### 13. Catalogue data-only complet

Le sous-projet `ltsdk-data` contient une source plus riche que le snapshot
actuellement embarqué : personnages et alias, costumes, body parts, modèles,
portraits, effets, sons, voix, movesets, preuves, missions, difficultés, rangs et
offsets runtime.

**Ajout intéressant :** importer/générer depuis ce format au lieu de maintenir
plusieurs JSON aplatis à la main. Les données incertaines peuvent rester assorties
d'un niveau de confiance et d'une preuve.

**Précaution :** `runtime_offsets.json` ne doit pas être présenté comme donnée
stable inter-version. Il faut l'associer à une empreinte/version de l'exécutable.

**Priorité / confiance :** P1, format confirmé, complétude variable.

### 14. Édition LINKDATA au niveau ligne

`LaughTaleSDK` remplace aujourd'hui un payload/moveset complet. L'ancien SDK
possédait aussi des primitives pour parser les sections LINKDATA et remplacer,
insérer ou supprimer une ligne de taille fixe.

**Ajout intéressant :** une API Rust interne de patch structuré, puis des
contrats métier spécialisés. Éviter d'exposer directement
`linkdata.replaceRow({ file, entry, section, row, bytes })` aux scripts normaux :
ce serait recréer une API bas niveau omniprésente.

**Priorité / confiance :** P1 pour la bibliothèque interne, Archive pour un
contrat TypeScript brut.

### 15. Character ergonomics et détails runtime

L'ancienne API avait `character.get` et des méthodes d'extension sur un
`Character`. Le runtime suivait aussi `runtime_id`, `alt_id`, flags, pointeur de
joueur local et propriétaire FX.

**Ajouts intéressants :**

- `character.get` avec erreur explicite, en complément de `find` ;
- objet retourné enrichi par les costumes/movesets connus ;
- `player.current` enrichi avec forme/variant et équipe active ;
- méthodes ergonomiques générées seulement si RustTS les supporte proprement.

Les pointeurs et flags inconnus restent privés.

**Priorité / confiance :** P1.

### 16. NPC/forms director

L'ancienne Cheat Table et les notes associées contiennent une grande table
`actor_id` / `slot_or_form_id`, y compris NPC, boss et transformations. Trois
sites de lecture et un ancien patch de personnage forcé ont été documentés.

**Ajout intéressant :** commencer par un `character.onActorResolved` ou un outil
de diagnostic qui enrichit la banque d'ids. Un futur `player.forceCharacter` ou
`player.forceForm` ne doit arriver qu'après validation des modèles, squelettes,
movesets, actions spéciales et FX nécessaires.

**Priorité / confiance :** P1 pour la sonde, P2/Archive pour forcer un NPC.

### 17. Special move director

Une ancienne piste CT expose les quatre emplacements de coups spéciaux et une
structure de movelist/combo.

**Ajout intéressant :** lire puis modifier les coups équipés par direction, avec
validation par personnage.

**Priorité / confiance :** P2, piste seulement ; la structure doit être
redécouverte sur le build courant.

### 18. Move/animation/effect observer

Des adresses historiques existent pour le move id et l'animation id. Croisées
avec l'observer FX et le personnage actif déjà présents, elles permettraient de
relier les lignes de moveset au comportement réel en jeu.

**Ajout intéressant :** un outil de reverse engineering qui journalise
`characterId`, `moveId`, `animationId` et `effectId`, avant toute API de gameplay.

**Priorité / confiance :** P2, piste très utile pour construire les futurs
contrats moveset.

## P2 - Expérience développeur et diagnostics

### 19. CLI modder `sdkt`

L'ancien outil proposait plusieurs idées encore absentes :

- initialisation d'un projet TypeScript ;
- génération/installation des types ;
- `check` et mode watch ;
- validation de `mod.toml` et de son entrypoint ;
- validation des imports relatifs ;
- validation des payloads FX et moveset avec ligne/colonne ;
- packaging ZIP ;
- lancement du jeu ;
- lecture/écriture de configuration.

**À récupérer :** les parcours utilisateur et les diagnostics. La génération de
types doit rester celle de RustTS ; ne pas porter l'ancien renderer de schéma.

**Priorité / confiance :** P2, confirmé et testable hors jeu.

### 20. Debug memory watches

Le plugin `debug` savait décrire des watches typées, résoudre des adresses et
lire périodiquement des valeurs. C'est utile pour le reverse engineering sans
ajouter chaque probe au cœur du SDK.

**Ajout intéressant :** outil développeur explicitement dangereux et désactivé
par défaut, avec lectures seules en première version. Il ne doit pas être exposé
aux mods distribués comme une capacité normale.

**Priorité / confiance :** P2.

### 21. Overlay de diagnostic

Un plugin overlay et des panels existaient. Une version légère pourrait afficher
mods chargés, erreurs RustTS, personnage/mission/difficulté courants, patches
actifs et conflits de mutations.

**Priorité / confiance :** P2. Garder l'overlay découplé des contrats métier afin
qu'il consomme les mêmes snapshots et diagnostics que les logs.

### 22. Configuration structurée par mod

L'ancien host avait un registre de schémas de configuration et le runtime avait
de nombreuses options de probes. LaughTaleSDK gagnerait à offrir un accès typé à
la configuration du mod, sans réintroduire le catalogue de services/plugins.

**API cible éventuelle :** `config.get` validé par un schéma déclaré dans
`mod.toml`, avec valeurs par défaut et rechargement seulement si RustTS sait le
gérer proprement.

**Priorité / confiance :** P2.

### 23. Logs plus riches

Seul `log.info` est public aujourd'hui. Ajouter `log.debug`, `log.warn` et
`log.error`, avec `mod_id` injecté par le host, rendrait les futurs probes et
directors beaucoup plus exploitables.

**Priorité / confiance :** P1/P2, faible risque.

### 24. Conflits et composition des mutations

L'ancien bridge avertissait quand plusieurs mods écoutaient le même événement et
pouvaient modifier le même aspect. Cette idée devient importante dès que rewards,
rangs ou difficulté sont mutables.

**Ajout intéressant :** journaliser la provenance de chaque mutation, définir un
ordre déterministe et refuser les mutations incompatibles. Pour les
multiplicateurs, une composition explicite peut être autorisée ; pour
`setTotal`, une règle de conflit est nécessaire.

**Priorité / confiance :** P1 dès la première mutation reward.

### 25. Santé des hooks et compatibilité de build

Les vieux probes utilisaient signatures, RVA attendues, vérification des octets
et limites de logs. Ces garde-fous sont plus intéressants que leur infrastructure
de plugin.

**Ajout intéressant :** un rapport centralisé par capacité : `available`,
`unsupported_build`, `signature_missing`, `bytes_mismatch`, `installed`. Les
contrats dépendants doivent retourner une erreur métier claire plutôt que paniquer
ou écrire malgré un mismatch.

**Priorité / confiance :** P1 avant toute nouvelle écriture mémoire.

## Archive - Idées à garder sans les intégrer au cœur

### 26. Cheats et qualité de vie

Les notes recensent : jauge de coup spécial infinie, K.O. illimités, stamina
infinie et skip de cutscene de coup spécial. Ce sont de bons exemples de mods,
mais pas des responsabilités du SDK. Une fois les primitives métier disponibles,
ils peuvent vivre comme mods TypeScript séparés ou comme outils debug.

### 27. Nouveaux rangs SS/SSS/X et UI de difficulté

Les clés de texte et quelques références UI sont connues, mais l'atlas/layout
n'est pas cartographié. Ajouter de vrais nouveaux ids de rang ou difficulté exige
plus que renommer une chaîne. Conserver le sujet comme objectif long terme ; ne
pas l'exposer avant que calcul, sauvegarde, reward et UI acceptent tous la valeur.

### 28. Analyseurs mémoire génériques

`value_scan_probe`, `entity_counter_probe` et `fixed_data_probe` sont utiles pour
le reverse engineering. Ils ne doivent pas devenir une API publique générique de
scan/read/write mémoire. Les résultats confirmés doivent être promus vers des
contrats métier dédiés.

## Ordre de récupération recommandé

1. Importer le format data-only `game/` + `missions/` et exposer
   `mission.find/list/current`.
2. Ajouter `difficulty.current` et `difficulty.onChanged` en lecture seule.
3. Ajouter `rank.onResult` avec le breakdown et le contexte immutable complet.
4. Ajouter `rewards.onGranted`, encore en lecture seule.
5. Ajouter `rewards.onCalculating` et uniquement la mutation Berry confirmée,
   avec provenance et politique de conflit.
6. Porter le bypass Easy S/S+ derrière une capacité vérifiée par build.
7. Construire le reward scaling puis l'enemy stats scaling comme politiques
   séparées.
8. Seulement ensuite composer un preset de difficulté Nightmare.
9. Déplacer les sondes restantes vers une surface diagnostic explicite et
   désactivée par défaut.

## Règles de récupération

- RustTS reste propriétaire de la VM, du registry, des callbacks et du SDK TS
  généré.
- Chaque nouveau domaine doit être un module métier local, pas une nouvelle
  crate ou un plugin DLL par fonctionnalité.
- Les ids structurés utilisent enums/newtypes ; les pointeurs, RVA et offsets ne
  traversent jamais la frontière TypeScript.
- Toute écriture mémoire vérifie le build, la signature et les octets attendus,
  puis s'applique de façon transactionnelle quand plusieurs sites sont requis.
- Les observations non confirmées restent dans les données avec leur preuve ;
  elles ne deviennent pas des noms d'API définitifs.
- Les snapshots d'événement sont immutables. Les modifications passent par une
  liste de mutations typées, validées après le callback.
- Une fonctionnalité n'est annoncée comme supportée qu'après un test hors jeu et
  une preuve in-game sur le build ciblé.

## Sources anciennes les plus utiles

- `../oppw4-sdk/docs/JS-API.md`
- `../oppw4-sdk/docs/reverse-notes/difficulty-reward-ghidra-2026-05-20.md`
- `../oppw4-sdk/docs/reverse-notes/ct-oppw4-2-analysis-2026-05-20.md`
- `../oppw4-sdk/ltsdk-data/`
- `../oppw4-sdk/crates/sdk-runtime-schema/`
- `../oppw4-sdk/sdk/plugins/runtime/src/mission/`
- `../oppw4-sdk/sdk/plugins/runtime/src/rewards/`
- `../oppw4-sdk/sdk/plugins/runtime/src/reverse/`
- `../oppw4-sdk/apps/sdkt/`
- `../lt-sdk/crates/services/`
