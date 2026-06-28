const zoro = character.find({ id: "zoro" }).character;

if (!zoro?.moveset) {
  log.info({ message: "zoro has no known moveset target" });
} else {
  const result = moveset.replace({
    characterId: zoro.id,
    payload: "zoro_new_world_moveset.bin",
  });

  log.info({
    message: `replace accepted=${result.accepted} entry=${result.entry ?? "none"}`,
  });
}

ctx.on("player.characterChanged", event => {
  log.info({ message: `current=${event.currentCharacterId}` });
});

ctx.on("game.tick", event => {
  if (event.frame % 60 === 0) {
    log.info({ message: `tick=${event.frame}` });
  }
});
