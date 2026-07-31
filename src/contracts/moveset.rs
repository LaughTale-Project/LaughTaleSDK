use crate::data::find_character;
use crate::limits::validate_mod_payload_size;
use crate::linkdata::LinkDataFile;
use crate::{diagnostics, game, linkdata};
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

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
    pub payload_size: Option<u64>,
    pub patch_count: Option<usize>,
    pub reason: Option<String>,
}

pub struct MovesetReplace;

impl HostContract for MovesetReplace {
    const NAME: &'static str = "moveset.replace";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["moveset", "replace"];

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
                payload_size: None,
                patch_count: None,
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
                payload_size: None,
                patch_count: None,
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
                    payload_size: None,
                    patch_count: None,
                    reason: Some(reason),
                });
            }
        };
        let payload_size = match std::fs::metadata(&payload_path) {
            Ok(metadata) => metadata.len(),
            Err(error) => {
                return Ok(MovesetReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    payload: input.payload,
                    linkdata_file: Some(moveset.linkdata_file),
                    entry: Some(moveset.entry),
                    payload_size: None,
                    patch_count: None,
                    reason: Some(format!(
                        "failed to read payload metadata {}: {error}",
                        payload_path.display()
                    )),
                });
            }
        };
        if let Err(reason) =
            validate_mod_payload_size(payload_size, &payload_path.display().to_string())
        {
            return Ok(MovesetReplaceOutput {
                accepted: false,
                character_id: character.id,
                payload: input.payload,
                linkdata_file: Some(moveset.linkdata_file),
                entry: Some(moveset.entry),
                payload_size: Some(payload_size),
                patch_count: None,
                reason: Some(reason),
            });
        }
        let payload_bytes = match std::fs::read(&payload_path) {
            Ok(bytes) => bytes,
            Err(error) => {
                return Ok(MovesetReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    payload: input.payload,
                    linkdata_file: Some(moveset.linkdata_file),
                    entry: Some(moveset.entry),
                    payload_size: None,
                    patch_count: None,
                    reason: Some(format!(
                        "failed to read payload {}: {error}",
                        payload_path.display()
                    )),
                });
            }
        };
        if payload_bytes.is_empty() {
            return Ok(MovesetReplaceOutput {
                accepted: false,
                character_id: character.id,
                payload: input.payload,
                linkdata_file: Some(moveset.linkdata_file),
                entry: Some(moveset.entry),
                payload_size: Some(0),
                patch_count: None,
                reason: Some("payload is empty".to_string()),
            });
        }
        let payload_size = payload_bytes.len() as u64;
        let report = match linkdata::replace_entry(
            "ltsdk2.moveset",
            LinkDataFile::A,
            moveset.entry,
            payload_bytes,
        ) {
            Ok(report) => report,
            Err(error) => {
                return Ok(MovesetReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    payload: input.payload,
                    linkdata_file: Some(moveset.linkdata_file),
                    entry: Some(moveset.entry),
                    payload_size: Some(payload_size),
                    patch_count: None,
                    reason: Some(error),
                });
            }
        };
        diagnostics::write_log(format!(
            "moveset.replace accepted character={} file={} entry={} payload={} bytes={} patches={}",
            character.id,
            moveset.linkdata_file,
            moveset.entry,
            payload_path.display(),
            payload_size,
            report.patch_count
        ));

        Ok(MovesetReplaceOutput {
            accepted: true,
            character_id: character.id,
            payload: input.payload,
            linkdata_file: Some(moveset.linkdata_file),
            entry: Some(moveset.entry),
            payload_size: Some(payload_size),
            patch_count: Some(report.patch_count),
            reason: None,
        })
    }
}
