//! Small, explicit OPPW4 data surface for the first contracts.
//!
//! This is not a replacement for `oppw4-data`. It is the minimal shape needed
//! to make the contracts useful and testable while LTSDK-2.0 stays contract-first.

use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use ts_embed_vm::TsSchema;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterInfo {
    pub id: String,
    pub display_name: String,
    pub aliases: Vec<String>,
    pub playable_id: Option<u32>,
    pub runtime_id: Option<u32>,
    pub boss_runtime_id: Option<u32>,
    pub model_id: Option<u32>,
    pub model_stem: Option<String>,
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
    character_table().to_vec()
}

#[must_use]
pub fn find_character(id_or_alias: &str) -> Option<CharacterInfo> {
    let needle = id_or_alias.trim().to_ascii_lowercase();
    character_table()
        .iter()
        .find(|character| {
            character.id == needle
                || character
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(&needle))
        })
        .cloned()
}

#[must_use]
pub fn find_character_by_runtime_id(runtime_id: u32) -> Option<CharacterInfo> {
    character_table()
        .iter()
        .find(|character| character.runtime_id == Some(runtime_id))
        .cloned()
}

fn character_table() -> &'static [CharacterInfo] {
    static CHARACTERS: OnceLock<Vec<CharacterInfo>> = OnceLock::new();
    CHARACTERS
        .get_or_init(|| {
            serde_json::from_str::<Vec<GeneratedCharacter>>(include_str!(
                "characters.generated.json"
            ))
            .expect("embedded character bank must be valid JSON")
            .into_iter()
            .map(CharacterInfo::from)
            .collect()
        })
        .as_slice()
}

#[derive(Debug, Deserialize)]
struct GeneratedCharacter {
    canonical: String,
    display_name: String,
    #[serde(default)]
    aliases: Vec<String>,
    playable_id: Option<u32>,
    runtime_id: Option<u32>,
    boss_runtime_id: Option<u32>,
    model_id: Option<u32>,
    model_stem: Option<String>,
    moveset_linkdata_entry: Option<u32>,
}

impl From<GeneratedCharacter> for CharacterInfo {
    fn from(value: GeneratedCharacter) -> Self {
        Self {
            id: value.canonical,
            display_name: value.display_name,
            aliases: value.aliases,
            playable_id: value.playable_id,
            runtime_id: value.runtime_id,
            boss_runtime_id: value.boss_runtime_id,
            model_id: value.model_id,
            model_stem: value.model_stem,
            moveset: value.moveset_linkdata_entry.map(|entry| MovesetInfo {
                linkdata_file: String::from("LINKDATA_A"),
                entry,
            }),
        }
    }
}
