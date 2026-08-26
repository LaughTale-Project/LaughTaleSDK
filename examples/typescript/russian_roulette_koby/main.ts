import { game, koby, log, overlay } from "oppw4";

// Safe character IDs from the Koby character-picker table. Koby itself is excluded.
const CHARACTER_POOL: readonly number[] = [
  0, 1, 3, 4, 5, 9, 10, 11, 12, 13, 14, 15, 16, 18, 19, 20, 23, 24, 26, 27,
  28, 30, 31, 32, 35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49,
  50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67,
  68, 69, 70, 71, 72, 73, 75, 76, 77,
];

let lastFloor: number | null = null;
let status = "waiting for Koby mode";

function chooseCharacter(): number {
  return CHARACTER_POOL[Math.floor(Math.random() * CHARACTER_POOL.length)];
}

function rollForCurrentFloor() {
  const result = koby.setCharacter({ characterId: chooseCharacter() });
  if (result.accepted) {
    status = "armed";
  } else {
    status = "unavailable";
    log.warn({ message: `Koby character override unavailable: ${result.reason ?? "unknown error"}` });
  }
}

function publish() {
  const state = koby.current({});
  overlay.registerTab({
    id: "russian_roulette_koby",
    title: "Russian Roulette Koby",
    widgets: [
      { kind: "text", value: "NIGHTLY — not production-ready" },
      { kind: "heading", label: "Koby mode" },
      { kind: "keyValue", label: "status", value: status },
      {
        kind: "keyValue",
        label: "floor",
        value: state.floor == null ? "waiting" : String(state.floor),
      },
      { kind: "keyValue", label: "character", value: "???" },
    ],
  });
}

// This first call installs the generic native API. The selected character is never published.
rollForCurrentFloor();
publish();

game.onTick(() => {
  const state = koby.current({});
  if (typeof state.floor !== "number" || state.floor === lastFloor) return;

  lastFloor = state.floor;
  rollForCurrentFloor();
  publish();
});
