import { difficulty, log, rank, rewards } from "oppw4";

difficulty.onChanged(ctx => {
  log.info({
    message: `difficulty ${ctx.previous} -> ${ctx.current} mission=${ctx.mission.id}`,
  });
});

rank.onResult(ctx => {
  const result = ctx.result;
  log.info({
    message: `result mission=${result.missionRuntimeId} final=${result.finalGrade.grade ?? `unknown(${result.finalGrade.rawSlot})`} count=${result.count.grade ?? "unknown"} time=${result.time.grade ?? "unknown"}`,
  });
});

rewards.onGranted(ctx => {
  const reward = ctx.rewards;
  log.info({
    message: `rewards berry=${reward.berry ?? 0} crewPoints=${reward.crewPoints ?? 0} medals=${reward.medals.length}`,
  });
});
