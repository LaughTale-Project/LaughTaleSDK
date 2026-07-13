# Recherche LINKDATA : Yamato

Cette note consigne une analyse faite sur une archive `LINKDATA_A.BIN` moddee.
Les fichiers de jeu, les payloads decomposes et les JSON d'inspection ont ete
utilises uniquement en dehors du depot ; ils ne sont pas redistribues ici.

## Resultats confirmes

- Yamato normal a `playable_id = 171`, `runtime_id = 71` et le modele
  `MDLC058_Yamato`.
- Le moveset Yamato de l'archive analysee est l'entree `239` de `LINKDATA_A`.
  Le catalogue du SDK associe donc Yamato a `moveset_linkdata_entry = 239`.
- L'entree `240` est une copie binaire exacte de l'entree `239` : meme taille
  (143 440 octets) et aucun octet different. Elle peut correspondre a une
  variante/form interne, mais l'association precise reste a confirmer en jeu.
- L'archive analysee contient 3 706 entrees. Les 200 entrees reconnues comme
  movesets ne suffisent donc pas pour suivre les references de ressources.
- Un moveset valide est compose de 18 sections. Les sections sont des tables de
  lignes binaires a taille fixe ou de tables vides ; ce ne sont pas des G1A ni
  des squelettes.

## IDs lies a Yamato

Les valeurs comprises autour de `0x000AFC80` a `0x000B0036` sont reutilisees
entre les sections 0, 2 et 3 du moveset 239/240. Elles sont des candidates
prioritaires pour des IDs de motion/action ou des IDs de ressources associees.
Exemples observes :

```text
0x000AFC80
0x000AFD21
0x000AFE6A
0x000AFFB4
0x000B002C
```

Ils ne sont pas des offsets locaux au payload : plusieurs sont aussi trouves
dans des entrees non-moveset de la meme archive.

| ID | Entrees externes observees | Observation |
| --- | --- | --- |
| `0x000AFC80` | `66` | cle de la ligne 628 d'une table de 646 lignes de 80 octets |
| `0x000AFFB4` | `59`, `60`, `61`, `63`, `64` | referencee par plusieurs tables globales |
| `0x000B002C` | `2557`, `2558`, `2559`, `2560` | referencee repetitivement dans quatre grandes tables |

Dans l'entree `66`, la ligne indexee par `0x000AFC80` ne contient ni chemin ni
nom de fichier G1A lisible. Elle ressemble a une fiche de resource/configuration
avec des flags et parametres binaires. La presence de l'ID comme cle globale est
confirmee ; sa semantique exacte (motion, animation, FX ou autre resource) ne
l'est pas encore.

Les IDs `0x0007B...` et `0x00092...` observes dans certaines sections sont tres
reutilises par de nombreux personnages. Ils sont donc plus probablement des
references globales de systeme/FX que des animations propres a Yamato.

## Conclusion et prochaine piste

`LINKDATA_A` fournit des IDs, des transitions et des parametres de combat. Il
ne fournit pas de chemin G1A en clair dans les tables inspectees. La prochaine
etape est de croiser les IDs Yamato avec les tables de ressources chargees avec
`MDLC058_Yamato` et `MDLC059_Yamato_HB`, puis de rechercher une liaison vers un
asset G1A ou vers son hash. Le G1A devra ensuite etre parse (header, clips,
keyframes et compression), pas necessairement decrypte.
