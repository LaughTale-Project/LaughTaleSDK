# Overlay eGUI / DirectX 9

Le jeu et le loader existants utilisent DirectX 9. Le SDK installe donc deux
hooks sur la vtable `IDirect3DDevice9` : `Present` pour rendre eGUI et `Reset`
pour libérer/recréer les ressources GPU. La fenêtre du jeu est sous-classée
pour transmettre les entrées à eGUI. `F10` affiche ou masque l'overlay.

Le thread de rendu n'exécute jamais TypeScript. Un mod publie à la place un
modèle UI sérialisable et borné :

```ts
import { overlay } from "oppw4";

overlay.registerTab({
  id: "status",
  title: "Mon mod",
  widgets: [
    { kind: "heading", label: "État" },
    { kind: "keyValue", label: "combo", value: "42" },
    { kind: "progress", label: "charge", progress: 0.75 },
    { kind: "button", id: "reset", label: "Reset" },
  ],
});

overlay.onAction(action => {
  if (action.tabId === "status" && action.widgetId === "reset") {
    // mutation côté mod, sur le thread d'événements RustTS
  }
});
```

Chaque tab est automatiquement associé à l'ID du mod par le prelude LTSDK.
Deux mods peuvent donc employer le même `id` sans s'écraser et un mod ne reçoit
que ses propres actions. Un nouvel appel `registerTab` remplace atomiquement le
snapshot précédent. `overlay.unregisterTab("status")` retire le tab.

Widgets initiaux : `heading`, `text`, `keyValue`, `separator`, `progress` et
`button`. Les tabs, widgets, chaînes et actions en attente ont des limites
strictes pour protéger le thread de rendu.

Quand le flag debug du loader est actif, le SDK ajoute un tab natif `Debug` :
statistiques VM/scripts, frame, mission et difficulté, personnage actif,
payloads découverts et nombre de remplacements RDB/LINKDATA. Ce tab utilise le
même registre que les mods mais ne dépend pas de QuickJS.

## Limites de la première intégration

- Backend ciblé et compilé pour Windows x64 / DirectX 9 ; validation visuelle
  encore nécessaire dans OPPW4.
- Les entrées sont transmises à eGUI et au jeu. La capture exclusive devra être
  validée en jeu avant de bloquer certains messages `WndProc`.
- Une panique du renderer est interceptée à la frontière du hook et désactive
  l'overlay pour la session, sans empêcher l'appel du `Present` original.
