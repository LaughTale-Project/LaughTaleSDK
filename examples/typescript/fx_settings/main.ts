import { fx, log, overlay } from "oppw4";

const effectName = "fx_settings.preview";
let effectId = 2830;
let force = true;
let speed = 0.6;
let loopStart = 0.1;
let loopEnd = 1.9;
let status = "Ready";

function publish() {
  overlay.registerTab({
    id: "fx",
    title: "FX Settings",
    widgets: [
      { kind: "heading", label: "Live effect" },
      {
        kind: "number",
        id: "effect_id",
        label: "Effect ID",
        numberValue: effectId,
        min: 0,
        max: 4294967295,
        step: 1,
      },
      { kind: "checkbox", id: "force", label: "Force effect ID", checked: force },
      {
        kind: "slider",
        id: "speed",
        label: "Speed",
        numberValue: speed,
        min: 0.05,
        max: 3,
        step: 0.05,
      },
      {
        kind: "slider",
        id: "loop_start",
        label: "Loop start",
        numberValue: loopStart,
        min: 0,
        max: 10,
        step: 0.05,
      },
      {
        kind: "slider",
        id: "loop_end",
        label: "Loop end",
        numberValue: loopEnd,
        min: 0,
        max: 10,
        step: 0.05,
      },
      { kind: "separator" },
      { kind: "button", id: "apply", label: "Apply effect" },
      { kind: "button", id: "clear", label: "Clear effect" },
      { kind: "text", value: status },
    ],
  });
}

overlay.onAction(action => {
  switch (action.widgetId) {
    case "effect_id":
      effectId = Math.max(0, Math.floor(action.numberValue ?? effectId));
      break;
    case "force":
      force = action.checked ?? force;
      break;
    case "speed":
      speed = action.numberValue ?? speed;
      break;
    case "loop_start":
      loopStart = action.numberValue ?? loopStart;
      break;
    case "loop_end":
      loopEnd = action.numberValue ?? loopEnd;
      break;
    case "apply": {
      const result = fx.add(effectName, {
        effectId,
        force,
        timing: { speed, loopStart, loopEnd },
      });
      status = result.accepted
        ? `Active: effect ${result.effectId}`
        : `Failed: ${result.reason ?? "unknown error"}`;
      log.info({ message: `fx_settings apply effect=${effectId} accepted=${result.accepted}` });
      break;
    }
    case "clear": {
      const result = fx.clear(effectName);
      status = result.accepted ? "Effect cleared" : `Failed: ${result.reason ?? "unknown error"}`;
      log.info({ message: `fx_settings clear accepted=${result.accepted}` });
      break;
    }
  }
  publish();
});

publish();

export function settingsStatus() {
  return { effectId, force, speed, loopStart, loopEnd, status };
}
