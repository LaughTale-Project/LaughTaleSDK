import { character, costume, log, rdb } from "oppw4";

const bigMom = character.find("big_mom").character;

if (!bigMom) {
  log.info({ message: "big_mom not found" });
} else {
  const costumeResult = costume.replace({
    characterId: bigMom.id,
    slot: "default",
    textures: [
      {
        part: "hair",
        usage: "albedo",
        payload: "linlin_hair.g1t",
      },
    ],
  });

  log.info({
    message: `costume accepted=${costumeResult.accepted} replacements=${costumeResult.replacements.length} reason=${costumeResult.reason ?? "none"}`,
  });

  const exactResult = rdb.replace({
    target: "MPR_Bound_Character_MPLC046Linlin_skin_kidss4m.g1t",
    payload: "linlin_skin.g1t",
  });

  log.info({
    message: `exact accepted=${exactResult.accepted} target=${exactResult.target} bytes=${exactResult.payloadSize ?? 0} reason=${exactResult.reason ?? "none"}`,
  });
}
