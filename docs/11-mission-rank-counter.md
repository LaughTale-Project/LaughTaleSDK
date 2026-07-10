# 11 - Mission et RankCounter

Cette première verticale ajoute un contexte de mission réel et un compteur de
rang custom contrôlé par TypeScript. Elle ne porte pas l'ancien runtime entier.

## Contrats disponibles

```ts
import { mission, rank } from "oppw4";

const style = rank.createCounter({ name: "style" });

mission.onStart(ctx => {
  const hard = ctx.mission.difficulty === "hard";
  rank.counter.useForCount({
    counter: style,
    requirements: hard
      ? { c: 10_000, b: 25_000, a: 50_000, s: 80_000, sPlus: 120_000 }
      : { c: 5_000, b: 12_500, a: 25_000, s: 40_000, sPlus: 60_000 },
  });
});

export function addStylePoints(points: number) {
  return rank.counter.add({ counter: style, points });
}
```

Les paliers peuvent changer pendant la mission :

```ts
rank.counter.setRequirements({
  counter: style,
  requirements: {
    c: 20_000,
    b: 40_000,
    a: 60_000,
    s: 90_000,
    sPlus: 130_000,
  },
});
```

L'état courant reste inspectable :

```ts
const currentMission = mission.current({}).current;
const currentCounter = rank.counter.current({ counter: style });
```

## Cycle de vie

1. La pompe runtime lit `mission_id`, `mode_type` et `difficulty` dans l'état du
   jeu.
2. Une nouvelle paire mission/mode ouvre une session et émet `mission.onStart`.
3. Tous les compteurs existants sont remis à zéro.
4. `rank.counter.useForCount` sélectionne un compteur et ses paliers pour la
   session.
5. `rank.counter.add` et `setRequirements` mettent à jour le grade préparé.
6. Le hook du helper vanilla `count` retourne ce grade au jeu.
7. La sortie de mission fige les compteurs et émet `mission.onEnd`.

Le detour ne prend aucun verrou et n'appelle jamais QuickJS. Il lit seulement un
grade atomique calculé avant son passage.

## Validation et conflits

- Les paliers doivent respecter `C <= B <= A <= S <= S+`.
- Les additions qui dépasseraient un `u64` sont refusées.
- Un compteur ne peut être modifié qu'au cours de sa session active.
- Un seul compteur peut contrôler le critère `count` d'une mission. Une seconde
  tentative est refusée avec le nom du compteur déjà actif.
- Sous Windows, `useForCount` échoue si la signature du helper de rang n'est pas
  trouvée ou si le hook ne peut pas être installé.

## Limites de cette passe

- `RankCounter` est actuellement un handle typé. RustTS 0.1 ne permet pas encore
  à un `HostFunction` de renvoyer un objet host persistant avec des méthodes ;
  l'ergonomie finale `style.add(100)` demandera un wrapper TypeScript généré ou
  une extension de RustTS.
- RustTS 0.1 ne transmet pas encore l'identité du script appelant au contrat. Les
  handles sont non devinables et validés, mais l'isolation forte par `mod_id`
  reste à ajouter dans RustTS.
- Le compteur remplace le grade produit par le helper `count`, pas le rang temps
  ni la politique de fusion.
- Les paliers vanilla ne sont pas encore exposés : `rank.fromVanilla(...)` reste
  à implémenter après lecture fiable de la ligne active.
- `mission.onResult`, le gel exact au début du calcul de résultat, les rewards et
  le catalogue `mission.find/list` restent à faire.
- Les offsets mission sont ceux du build actuellement documenté. La détection
  d'empreinte de l'exécutable reste nécessaire avant de déclarer le support
  multi-version.

Le reste du backlog est détaillé dans `docs/10-legacy-feature-gap.md`.
La stratégie de découverte et de stabilisation des IDs mission est détaillée
dans `docs/12-mission-runtime-ids.md`.
