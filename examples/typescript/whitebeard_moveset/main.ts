const whitebeard = character.find({ id: "whitebeard" }).character;

if (!whitebeard?.moveset) {
  log.info({ message: "whitebeard has no known moveset target" });
} else {
  const result = moveset.replace({
    characterId: whitebeard.id,
    payload: "whitebeard_moveset.bin",
  });

  log.info({
    message: `whitebeard replace accepted=${result.accepted} entry=${result.entry ?? "none"}`,
  });
}

const aura = fx.setAura({
  preset: "greenGura",
  target: "localPlayer",
  force: true,
  timing: {
    speed: 0.6,
    loopStart: 0.1,
    loopEnd: 1.9,
  },
});

log.info({
  message: `fx aura accepted=${aura.accepted} installed=${aura.installed ?? "pending"}`,
});

let auraDisabled = false;
ctx.on("player.characterChanged", event => {
  log.info({ message: `current=${event.currentCharacterId}` });
});

ctx.on("game.tick", event => {
  if (event.frame % 60 === 0) {
    log.info({ message: `tick=${event.frame}` });
  }
  if (!auraDisabled && event.frame >= 3600) {
    auraDisabled = true;
    const disabled = fx.disableAura({});
    log.info({ message: `fx aura disabled=${disabled.accepted} installed=${disabled.installed ?? "pending"}` });
  }
});
