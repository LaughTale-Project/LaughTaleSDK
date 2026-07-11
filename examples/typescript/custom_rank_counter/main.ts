import { log, mission, rank } from "oppw4";

const kills = rank.createCounter({ name: "kills", type: "count" });
const clearTime = rank.createCounter({ name: "clear_time", type: "time" });

mission.onStart(ctx => {
  const hard = ctx.mission.difficulty === "hard";
  const count = kills.useRequirements(
    hard
      ? { c: 500, b: 750, a: 1_000, s: 1_300, sPlus: 1_600 }
      : { c: 300, b: 500, a: 700, s: 900, sPlus: 1_200 },
  );
  const time = clearTime.useRequirements(
    hard
      ? { c: 1_200, b: 900, a: 720, s: 600, sPlus: 480 }
      : { c: 1_500, b: 1_200, a: 900, s: 720, sPlus: 600 },
  );
  if (!count.accepted || !time.accepted) {
    log.info({ message: `rank counter rejected: ${count.reason ?? time.reason}` });
  }
});

export function counterStatus() {
  return {
    count: kills.current(),
    time: clearTime.current(),
  };
}
