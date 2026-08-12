import { fx, overlay } from "oppw4";

let effectId = 2830;
let r = 0.2;
let g = 0.7;
let b = 1.0;
let a = 1.0;
let status = "Ready";

function publish() {
  overlay.registerTab({
    id: "rgba",
    title: "FX RGBA Color",
    widgets: [
      { kind: "heading", label: "Local-player FX color" },
      {
        kind: "number",
        id: "effect_id",
        label: "Effect ID",
        numberValue: effectId,
        min: 0,
        max: 4294967295,
        step: 1,
      },
      { kind: "slider", id: "r", label: "Red", numberValue: r, min: 0, max: 1, step: 0.01 },
      { kind: "slider", id: "g", label: "Green", numberValue: g, min: 0, max: 1, step: 0.01 },
      { kind: "slider", id: "b", label: "Blue", numberValue: b, min: 0, max: 1, step: 0.01 },
      { kind: "slider", id: "a", label: "Alpha", numberValue: a, min: 0, max: 1, step: 0.01 },
      { kind: "separator" },
      { kind: "button", id: "apply", label: "Apply" },
      { kind: "button", id: "reset", label: "Reset" },
      { kind: "text", value: status },
    ],
  });
}

overlay.onAction(action => {
  switch (action.widgetId) {
    case "effect_id":
      effectId = Math.max(0, Math.floor(action.numberValue ?? effectId));
      break;
    case "r":
      r = action.numberValue ?? r;
      break;
    case "g":
      g = action.numberValue ?? g;
      break;
    case "b":
      b = action.numberValue ?? b;
      break;
    case "a":
      a = action.numberValue ?? a;
      break;
    case "apply": {
      const result = fx.setRGBAColor({
        effectId,
        target: "localPlayer",
        color: { r, g, b, a },
      });
      status = result.applied ? "Applied" : (result.accepted ? "Armed" : (result.reason ?? "Rejected"));
      if (result.color) {
        ({ r, g, b, a } = result.color);
      }
      break;
    }
    case "reset": {
      const result = fx.clearRGBAColor({});
      status = result.accepted ? "Cleared" : (result.reason ?? "Clear failed");
      break;
    }
  }
  publish();
});

publish();

export function rgbaStatus() {
  return { effectId, color: { r, g, b, a }, status };
}
