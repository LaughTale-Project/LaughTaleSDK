import { fx, player } from "oppw4";

player.onCharacterChanged(character => {
  if (character.id === "zoro") {
    fx.add("aura_zoro", {
      effectId: 2830,
      force: true,
      timing: {
        speed: 0.6,
        loopStart: 0.1,
        loopEnd: 1.9,
      },
    });
  } else {
    fx.clear("aura_zoro");
  }
});
