use crate::data::find_character;
use crate::{diagnostics, game, linkdata};
use plugin_sdk::linkdata::LinkDataFile;
use serde::{Deserialize, Serialize};
use ts_embed_vm::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovesetReplaceInput {
    pub character_id: String,
    pub payload: String,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovesetReplaceOutput {
    pub accepted: bool,
    pub character_id: String,
    pub payload: String,
    pub linkdata_file: Option<String>,
    pub entry: Option<u32>,
    pub reason: Option<String>,
}

pub struct MovesetReplace;

impl HostContract for MovesetReplace {
    const NAME: &'static str = "moveset.replace";

    fn schema() -> Schema {
        MovesetReplaceInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for MovesetReplace {
    type Input = MovesetReplaceInput;
    type Output = MovesetReplaceOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let Some(character) = find_character(&input.character_id) else {
            return Ok(MovesetReplaceOutput {
                accepted: false,
                character_id: input.character_id,
                payload: input.payload,
                linkdata_file: None,
                entry: None,
                reason: Some(String::from("unknown character")),
            });
        };

        let Some(moveset) = character.moveset else {
            return Ok(MovesetReplaceOutput {
                accepted: false,
                character_id: character.id,
                payload: input.payload,
                linkdata_file: None,
                entry: None,
                reason: Some(String::from("character has no known moveset entry")),
            });
        };

        let payload_path = match game::resolve_mod_payload(&input.payload) {
            Ok(path) => path,
            Err(reason) => {
                diagnostics::write_log(format!(
                    "moveset.replace rejected character={} payload={} reason={reason}",
                    character.id, input.payload
                ));
                return Ok(MovesetReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    payload: input.payload,
                    linkdata_file: Some(moveset.linkdata_file),
                    entry: Some(moveset.entry),
                    reason: Some(reason),
                });
            }
        };
        let payload_bytes = match std::fs::read(&payload_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Ok(MovesetReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    payload: input.payload,
                    linkdata_file: Some(moveset.linkdata_file),
                    entry: Some(moveset.entry),
                    reason: Some(format!(
                        "failed to read payload {}: {error}",
                        payload_path.display()
                    )),
                });
            }
        };
        if let Err(error) = linkdata::replace_entry(
            "ltsdk2.moveset",
            LinkDataFile::A,
            moveset.entry,
            payload_bytes,
        ) {
            return Ok(MovesetReplaceOutput {
                accepted: false,
                character_id: character.id,
                payload: input.payload,
                linkdata_file: Some(moveset.linkdata_file),
                entry: Some(moveset.entry),
                reason: Some(error),
            });
        }
        diagnostics::write_log(format!(
            "moveset.replace registered character={} entry={} payload={}",
            character.id,
            moveset.entry,
            payload_path.display()
        ));

        Ok(MovesetReplaceOutput {
            accepted: true,
            character_id: character.id,
            payload: input.payload,
            linkdata_file: Some(moveset.linkdata_file),
            entry: Some(moveset.entry),
            reason: None,
        })
    }
}
