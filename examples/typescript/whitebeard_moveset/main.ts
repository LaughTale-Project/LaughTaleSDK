import { character, game, log, moveset, player } from "oppw4";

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

player.onCharacterChanged(event => {
  log.info({ message: `current=${event.currentCharacterId}` });
});

game.onTick(event => {
  if (event.frame % 60 === 0) {
    log.info({ message: `tick=${event.frame}` });
  }
});
