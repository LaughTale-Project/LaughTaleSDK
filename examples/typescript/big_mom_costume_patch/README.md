# Big Mom costume patch example

Template non packagé automatiquement. Il montre les deux formes supportées aujourd'hui et il est exécuté par un test hors jeu avec des payloads factices:

- `costume.replace(...)` pour laisser LTSDK résoudre une texture depuis `oppw4-data/costumes.generated.json`;
- `rdb.replace(...)` comme échappatoire exacte quand le mapping costume n'est pas assez précis.

Pour tester ce template, copier le dossier dans `OPPW4/mods/`, puis ajouter de vrais payloads:

```text
big_mom_costume_patch/
  mod.toml
  main.ts
  linlin_hair.g1t
  linlin_skin.g1t
```

Les noms `linlin_hair.g1t` et `linlin_skin.g1t` sont des noms de payload du mod, pas des targets RDB. Les targets RDB restent côté `target` ou sont résolues par `costume.replace`.
