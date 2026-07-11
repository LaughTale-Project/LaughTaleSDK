# 11 - Mission et compteurs de rang vanilla

Cette verticale permet a un mod TypeScript de remplacer les conditions des deux
criteres de rang d'OPPW4 sans recreer son propre compteur de gameplay. Le jeu
continue de fournir le nombre de K.O. et le temps ecoule, puis conserve sa fusion
vanilla pour calculer le rang final.

## API TypeScript

```ts
import { mission, rank } from "oppw4";

const kills = rank.createCounter({ name: "kills", type: "count" });
const clearTime = rank.createCounter({
  name: "clear_time",
  type: "time",
  source: "vanilla",
});

mission.onStart(({ mission }) => {
  const hard = mission.difficulty === "hard";

  kills.useRequirements(
    hard
      ? { c: 500, b: 750, a: 1000, s: 1300, sPlus: 1600 }
      : { c: 300, b: 500, a: 700, s: 900, sPlus: 1200 },
  );

  clearTime.useRequirements(
    hard
      ? { c: 1200, b: 900, a: 720, s: 600, sPlus: 480 }
      : { c: 1500, b: 1200, a: 900, s: 720, sPlus: 600 },
  );
});
```

`counter.current()` retourne l'etat de configuration. Les methodes sont des
wrappers legers au-dessus des contrats generes par RustTS.

## Semantique

- `count`: une valeur plus haute est meilleure, donc `C <= B <= A <= S <= S+`.
- `time`: une valeur plus basse est meilleure, donc `C >= B >= A >= S >= S+`.
- Les valeurs doivent etre finies et positives ou nulles.

## Cycle de vie

1. `mission.onStart` fournit mission, mode et difficulte.
2. Le mod choisit ses conditions avec `useRequirements`.
3. Un compteur `count` et un compteur `time` peuvent etre actifs ensemble.
4. Le hook count utilise la valeur vanilla normalisee par le diviseur du jeu.
5. Le hook time utilise la valeur vanilla en secondes.
6. OPPW4 conserve sa fusion, ses caps et son rang final.
7. A la fin de mission, les politiques atomiques sont desactivees.

Les hooks ne prennent aucun verrou et n'appellent jamais QuickJS.

## Limites actuelles

- Seule la source `vanilla` existe.
- Le rang final reste calcule par OPPW4.
- `rank.onResult` et le snapshot final restent a ajouter.
- Les handles ne sont pas encore isoles fortement par mod.
- Les signatures doivent etre validees en jeu sur chaque build supporte.