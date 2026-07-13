import { game, log, overlay } from "oppw4";

let frame = 0;
let pings = 0;

function publishStatus() {
  overlay.registerTab({
    id: "status",
    title: "Status demo",
    widgets: [
      { kind: "heading", label: "TypeScript mod" },
      { kind: "keyValue", label: "frame", value: String(frame) },
      { kind: "progress", label: "cycle", progress: (frame % 300) / 300 },
      { kind: "separator" },
      { kind: "button", id: "ping", label: "Ping mod" },
    ],
  });
}

publishStatus();

game.onTick(event => {
  frame = event.frame;
  if (frame % 30 === 0) publishStatus();
});

overlay.onAction(action => {
  if (action.tabId === "status" && action.widgetId === "ping") {
    pings += 1;
    log.info({ message: "overlay ping received by overlay_status" });
  }
});

export function overlayStatus() {
  return { frame, pings };
}
