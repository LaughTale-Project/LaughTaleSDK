# 12 - IDs runtime des missions et plan de découverte

Ce document fixe ce que LTSDK sait déjà lire sur les missions et ce qui doit
encore être confirmé par observation en jeu. Les IDs runtime sont utilisables
dès maintenant pour les contrats et le `RankCounter`, mais ils ne constituent
pas encore un catalogue de missions nommé et documenté.

## État actuel

La chaîne mémoire actuellement utilisée est :

```text
OPPW4.exe + 0x1eba750 -> global root
global root + 0x18    -> global owner
global owner + 0x28   -> game state
```

Les champs de mission lus dans le `game state` sont :

```text
game state + 0x1d750 -> mission_id  : u16
game state + 0x1d753 -> mode_type   : u8
game state + 0x1d756 -> difficulty  : u8
```

Modes actuellement reconnus :

- `0` : `story`
- `1` : `freeLog`
- `2` : `treasureLog`

Difficultés actuellement reconnues :

- `0` : `easy`
- `1` : `normal`
- `2` : `hard`
- `3` : `superHard`
- autre valeur : `unknown`

Une valeur mémoire `35` est actuellement exposée comme :

```ts
{
  id: "mission_0035",
  runtimeId: 35,
}
```

`mission_0035` est un identifiant technique synthétique. Il ne prétend pas être
le nom définitif de la mission.

## Ce que la machine d'état considère comme une session

Une session est actuellement identifiée par le couple :

```text
(runtime_id, mode)
```

Le passage vers un autre couple émet :

1. `mission.onEnd` pour la session précédente ;
2. `mission.onStart` pour la nouvelle session.

Un changement de difficulté sur le même couple met à jour le snapshot courant
sans recréer la session. La séquence interne de mission augmente uniquement lors
d'un nouveau démarrage détecté.

Le `RankCounter` utilise cette séquence pour isoler sa valeur, ses paliers et son
état entre deux missions.

## Utilisation avant le catalogue définitif

Les mods peuvent filtrer directement par `runtimeId` :

```ts
mission.onStart(ctx => {
  if (ctx.mission.runtimeId !== 35) {
    return;
  }

  rank.counter.useForCount({
    counter: style,
    requirements: requirementsForMission35,
  });
});
```

Il est préférable de comparer `runtimeId` pour les recherches en cours. Le champ
`id` synthétique reste pratique pour les logs et les fixtures, mais pourra être
remplacé ou complété par un identifiant canonique issu du catalogue.

## Points à confirmer en jeu

Pour chaque mode et famille de missions, il faut vérifier :

- le moment où `mission_id` devient valide ;
- sa stabilité entre chargement, gameplay et écran de résultat ;
- le moment où il est remis à zéro ou remplacé ;
- les valeurs observées dans les menus et transitions ;
- si Story, Free Log et Treasure Log partagent le même espace d'IDs ;
- si un même ID désigne plusieurs missions selon le mode ;
- si les missions forcées de Treasure Log changent la difficulté effective ;
- si les DLC utilisent la même table et la même largeur d'ID ;
- si les redémarrages/checkpoints produisent une nouvelle session logique ;
- si le résultat conserve encore l'ID après la fin du gameplay ;
- si certaines phases utilisent un ID temporaire ou un cache distinct.

Il faut également confirmer que les offsets sont valides pour chaque build pris
en charge. Ils ne doivent jamais être considérés comme stables sans empreinte de
l'exécutable ou validation des signatures associées.

## Mission debug finder à ajouter

Le prochain outil de découverte doit rester en lecture seule. Il observe les
changements et écrit une ligne uniquement lorsqu'un champ utile change, avec un
rappel périodique limité pour les longues sessions.

Événement de démarrage attendu :

```text
mission_detected sequence=7 runtime_id=35 synthetic_id=mission_0035 mode=freeLog difficulty=hard previous_runtime_id=none active_character=zoro
```

Changement de difficulté :

```text
mission_difficulty_changed sequence=7 runtime_id=35 previous=normal current=hard
```

Entrée dans le résultat :

```text
mission_result sequence=7 runtime_id=35 mode=freeLog difficulty=hard count=1247 time_seconds=487.2 count_rank=S time_rank=A final_rank=S
```

Fin de session :

```text
mission_ended sequence=7 runtime_id=35 next_runtime_id=none
```

Les adresses et pointeurs bruts peuvent apparaître dans un log diagnostic séparé
activé explicitement, mais pas dans les payloads TypeScript publics.

## Données à capturer

Une observation utile contient au minimum :

- empreinte/version de `OPPW4.exe` ;
- date et version du SDK ;
- `runtime_id` ;
- mode ;
- difficulté sélectionnée et difficulté effective ;
- nom visible de la mission dans la langue du test ;
- contexte Story/Free Log/Treasure Log ;
- personnage actif ;
- rang et résultat lorsqu'ils sont disponibles ;
- source de la preuve : log, capture, LinkData ou analyse Ghidra.

Les valeurs incertaines restent des observations. Elles ne doivent pas être
promues directement en noms de champs définitifs.

## Catalogue cible

Après confirmation, les observations doivent alimenter des fichiers data-only :

```json
{
  "id": "canonical_mission_name",
  "display_name": "Visible mission name",
  "aliases": ["mission_0035"],
  "ids": {
    "runtime": 35,
    "linkdata": null
  },
  "modes": ["free_log"],
  "evidence": [
    {
      "kind": "runtime_log",
      "build": "<executable fingerprint>",
      "confidence": "confirmed"
    }
  ]
}
```

Le futur contrat pourra alors distinguer clairement :

```ts
interface MissionSnapshot {
  id: string;          // identifiant canonique si connu
  runtimeId: number;   // valeur réellement observée en mémoire
  displayName?: string;
  mode: MissionMode;
  difficulty: DifficultyId;
}
```

Si aucun mapping n'est connu, `id` conserve sa forme synthétique
`mission_NNNN` et `displayName` reste absent.

## Contrats futurs associés

Le catalogue permettra ensuite d'ajouter :

- `mission.find({ id })`
- `mission.find({ runtimeId })`
- `mission.list({ mode })`
- filtres par identifiant canonique ou alias dans les règles de rang
- données de difficulté, rang et rewards propres à chaque mission

Le debug finder doit précéder ces contrats afin de ne pas figer des associations
non confirmées dans l'API publique.

## Règles à conserver

- Les offsets et pointeurs restent dans `mission::memory`.
- La machine d'état manipule des snapshots typés, jamais des adresses.
- `runtimeId` est la preuve brute ; `id` et `displayName` viennent du catalogue.
- Une observation ne devient une donnée canonique qu'avec une preuve conservée.
- Le debug finder est en lecture seule.
- Les logs sont limités et déclenchés par changement d'état.
- Chaque mapping est associé au build du jeu sur lequel il a été observé.
