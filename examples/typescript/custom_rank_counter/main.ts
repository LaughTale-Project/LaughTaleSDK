import { log, mission, rank } from "oppw4";

const style = rank.createCounter({ name: "style" });

mission.onStart(ctx => {
  const hard = ctx.mission.difficulty === "hard";
  const configured = rank.counter.useForCount({
    counter: style,
    requirements: hard
      ? { c: 10_000, b: 25_000, a: 50_000, s: 80_000, sPlus: 120_000 }
      : { c: 5_000, b: 12_500, a: 25_000, s: 40_000, sPlus: 60_000 },
  });
  if (!configured.accepted) {
    log.info({ message: `rank counter rejected: ${configured.reason ?? "unknown"}` });
  }
});

export function addStylePoints(points: number) {
  return rank.counter.add({ counter: style, points });
}

export function makeFinalPhaseHarder() {
  return rank.counter.setRequirements({
    counter: style,
    requirements: {
      c: 20_000,
      b: 40_000,
      a: 60_000,
      s: 90_000,
      sPlus: 130_000,
    },
  });
}
