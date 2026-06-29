//! Small, explicit OPPW4 data surface for the first contracts.
//!
//! This is not a replacement for `oppw4-data`. It is the minimal shape needed
//! to make the contracts useful and testable while LTSDK-2.0 stays contract-first.

use serde::{Deserialize, Serialize};
use ts_embed_vm::TsSchema;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterInfo {
    pub id: String,
    pub display_name: String,
    pub aliases: Vec<String>,
    pub playable_id: Option<u32>,
    pub runtime_id: Option<u32>,
    pub model_id: Option<u32>,
    pub moveset: Option<MovesetInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovesetInfo {
    pub linkdata_file: String,
    pub entry: u32,
}

#[must_use]
pub fn characters() -> Vec<CharacterInfo> {
    vec![
        CharacterInfo {
            id: String::from("zoro"),
            display_name: String::from("Roronoa Zoro"),
            aliases: vec![String::from("roronoa_zoro"), String::from("zorro")],
            playable_id: Some(1),
            runtime_id: Some(1),
            model_id: Some(1),
            moveset: Some(MovesetInfo {
                linkdata_file: String::from("LINKDATA_A"),
                entry: 69,
            }),
        },
        CharacterInfo {
            id: String::from("luffy"),
            display_name: String::from("Monkey D. Luffy"),
            aliases: vec![String::from("mugiwara"), String::from("straw_hat")],
            playable_id: Some(0),
            runtime_id: Some(0),
            model_id: Some(0),
            moveset: None,
        },
        CharacterInfo {
            id: String::from("ace"),
            display_name: String::from("Portgas D. Ace"),
            aliases: Vec::new(),
            playable_id: Some(5),
            runtime_id: Some(5),
            model_id: Some(5),
            moveset: Some(MovesetInfo {
                linkdata_file: String::from("LINKDATA_A"),
                entry: 58,
            }),
        },
        CharacterInfo {
            id: String::from("newgate"),
            display_name: String::from("Edward Newgate"),
            aliases: vec![
                String::from("whitebeard"),
                String::from("edward_newgate"),
                String::from("barbe_blanche"),
            ],
            playable_id: Some(12),
            runtime_id: Some(12),
            model_id: Some(12),
            moveset: Some(MovesetInfo {
                linkdata_file: String::from("LINKDATA_A"),
                entry: 80,
            }),
        },
    ]
}

#[must_use]
pub fn find_character(id_or_alias: &str) -> Option<CharacterInfo> {
    let needle = id_or_alias.trim().to_ascii_lowercase();
    characters().into_iter().find(|character| {
        character.id == needle
            || character
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(&needle))
    })
}
