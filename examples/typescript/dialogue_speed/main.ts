import { dialogue, log, overlay } from "oppw4";

let speed = 2;

function publish() {
  const state = dialogue.current({});
  overlay.registerTab({
    id: "dialogue",
    title: "Dialogue",
    widgets: [
      { kind: "heading", label: "Dialogue speed" },
      { kind: "keyValue", label: "status", value: state.enabled ? "enabled" : "disabled" },
      { kind: "keyValue", label: "patches", value: String(state.patchCount) },
      {
        kind: "slider",
        id: "speed",
        label: "Speed multiplier",
        numberValue: speed,
        min: 0,
        max: 10,
        step: 0.25,
      },
      { kind: "button", id: "disable", label: "Restore vanilla" },
    ],
  });
}

function applySpeed(nextSpeed: number) {
  speed = nextSpeed;
  const result = dialogue.speed({ speed });
  if (!result.accepted) {
    log.warn({ message: `Dialogue speed unavailable: ${result.reason ?? "unknown error"}` });
  }
  publish();
}

applySpeed(speed);

overlay.onAction(action => {
  if (action.tabId !== "dialogue") return;
  if (action.widgetId === "speed" && typeof action.numberValue === "number") {
    applySpeed(action.numberValue);
  } else if (action.widgetId === "disable") {
    dialogue.disable({});
    publish();
  }
});
