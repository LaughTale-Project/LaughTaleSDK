import { fps, log, overlay } from "oppw4";

let targetFps = 120;

function publish() {
  const state = fps.current({});
  overlay.registerTab({
    id: "fps",
    title: "FPS",
    widgets: [
      { kind: "heading", label: "Frame rate" },
      { kind: "keyValue", label: "status", value: state.enabled ? "enabled" : "disabled" },
      {
        kind: "slider",
        id: "fps",
        label: "FPS target",
        numberValue: targetFps,
        min: 30,
        max: 360,
        step: 1,
      },
      { kind: "button", id: "disable", label: "Restore vanilla" },
    ],
  });
}

function applyTarget(nextFps: number) {
  targetFps = Math.round(nextFps);
  const result = fps.set({ fps: targetFps });
  if (!result.accepted) {
    log.warn({ message: `FPS patch unavailable: ${result.reason ?? "unknown error"}` });
  }
  publish();
}

applyTarget(targetFps);

overlay.onAction(action => {
  if (action.tabId !== "fps") return;
  if (action.widgetId === "fps" && typeof action.numberValue === "number") {
    applyTarget(action.numberValue);
  } else if (action.widgetId === "disable") {
    fps.disable({});
    publish();
  }
});
