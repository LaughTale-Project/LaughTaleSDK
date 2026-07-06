use std::collections::BTreeMap;

use crate::contracts::rdb::{RdbReplaceOutput, replace_rdb_target, validate_rdb_target};
use crate::data::{CostumeInfo, find_character};
use serde::{Deserialize, Serialize};
use ts_embed_vm::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeListInput {
    pub character_id: String,
    #[serde(default)]
    pub slot: Option<String>,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeListOutput {
    pub character_id: String,
    pub costumes: Vec<CostumeInfo>,
    pub reason: Option<String>,
}

pub struct CostumeList;

impl HostContract for CostumeList {
    const NAME: &'static str = "costume.list";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["costume", "list"];

    fn schema() -> Schema {
        CostumeListInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for CostumeList {
    type Input = CostumeListInput;
    type Output = CostumeListOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let Some(character) = find_character(&input.character_id) else {
            return Ok(CostumeListOutput {
                character_id: input.character_id,
                costumes: Vec::new(),
                reason: Some(String::from("unknown character")),
            });
        };

        let costumes = match input.slot {
            Some(slot) => character
                .costumes
                .into_iter()
                .filter(|costume| costume.id.eq_ignore_ascii_case(&slot))
                .collect(),
            None => character.costumes,
        };

        Ok(CostumeListOutput {
            character_id: character.id,
            costumes,
            reason: None,
        })
    }
}
#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeReplaceInput {
    pub character_id: String,
    pub slot: String,
    pub model: Option<String>,
    #[serde(default)]
    pub textures: Vec<CostumeTextureReplaceInput>,
    #[serde(default)]
    pub files: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeTextureReplaceInput {
    pub part: String,
    pub payload: String,
    pub usage: Option<String>,
    pub usage_code: Option<String>,
    pub variant: Option<String>,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeReplaceOutput {
    pub accepted: bool,
    pub character_id: String,
    pub slot: String,
    pub replacements: Vec<RdbReplaceOutput>,
    pub reason: Option<String>,
}

pub struct CostumeReplace;

impl HostContract for CostumeReplace {
    const NAME: &'static str = "costume.replace";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["costume", "replace"];

    fn schema() -> Schema {
        CostumeReplaceInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for CostumeReplace {
    type Input = CostumeReplaceInput;
    type Output = CostumeReplaceOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let Some(character) = find_character(&input.character_id) else {
            return Ok(rejected(
                input.character_id,
                input.slot,
                "unknown character",
            ));
        };
        let Some(costume) = character
            .costumes
            .iter()
            .find(|costume| costume.id.eq_ignore_ascii_case(&input.slot))
        else {
            return Ok(rejected(character.id, input.slot, "unknown costume slot"));
        };

        let mut planned = Vec::new();
        if let Some(model_payload) = input.model {
            let Some(target) = first_asset_name(costume, "g1m") else {
                return Ok(rejected(
                    character.id,
                    input.slot,
                    "costume has no model asset",
                ));
            };
            planned.push((target, model_payload));
        }

        for texture in input.textures {
            let matches = matching_textures(costume, &texture);
            if matches.is_empty() {
                return Ok(rejected(
                    character.id,
                    input.slot,
                    format!("unknown costume texture part={}", texture.part),
                ));
            }
            if matches.len() > 1 {
                return Ok(rejected(
                    character.id,
                    input.slot,
                    format!(
                        "ambiguous costume texture part={} matches={}",
                        texture.part,
                        matches.len()
                    ),
                ));
            }
            planned.push((matches[0].clone(), texture.payload));
        }

        for (target, payload) in input.files {
            planned.push((target, payload));
        }

        if planned.is_empty() {
            return Ok(rejected(
                character.id,
                input.slot,
                "no model, texture, or file replacement requested",
            ));
        }

        for (target, payload) in &planned {
            if let Err(output) = validate_rdb_target("ltsdk2.costume", target, payload) {
                return Ok(CostumeReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    slot: input.slot,
                    replacements: Vec::new(),
                    reason: output.reason,
                });
            }
        }

        let mut replacements = Vec::with_capacity(planned.len());
        for (target, payload) in planned {
            let output = replace_rdb_target("ltsdk2.costume", target, payload);
            if !output.accepted {
                return Ok(CostumeReplaceOutput {
                    accepted: false,
                    character_id: character.id,
                    slot: input.slot,
                    replacements,
                    reason: output.reason.clone(),
                });
            }
            replacements.push(output);
        }

        Ok(CostumeReplaceOutput {
            accepted: true,
            character_id: character.id,
            slot: input.slot,
            replacements,
            reason: None,
        })
    }
}

fn rejected(
    character_id: impl Into<String>,
    slot: impl Into<String>,
    reason: impl Into<String>,
) -> CostumeReplaceOutput {
    CostumeReplaceOutput {
        accepted: false,
        character_id: character_id.into(),
        slot: slot.into(),
        replacements: Vec::new(),
        reason: Some(reason.into()),
    }
}

fn first_asset_name(costume: &CostumeInfo, extension: &str) -> Option<String> {
    costume
        .assets
        .get(extension)
        .and_then(|assets| assets.first())
        .map(|asset| asset.name.clone())
}

fn matching_textures(costume: &CostumeInfo, input: &CostumeTextureReplaceInput) -> Vec<String> {
    costume
        .textures
        .iter()
        .filter(|texture| texture.part.eq_ignore_ascii_case(&input.part))
        .filter(|texture| {
            input
                .usage
                .as_deref()
                .is_none_or(|usage| texture.usage.eq_ignore_ascii_case(usage))
        })
        .filter(|texture| {
            input
                .usage_code
                .as_deref()
                .is_none_or(|usage_code| texture.usage_code.eq_ignore_ascii_case(usage_code))
        })
        .filter(|texture| input.variant.as_deref() == texture.variant.as_deref())
        .map(|texture| texture.name.clone())
        .collect()
}
