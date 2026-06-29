//! Small, explicit OPPW4 data surface for the first contracts.
//!
//! This is not a replacement for `oppw4-data`. It is the minimal shape needed
//! to make the contracts useful and testable while LTSDK-2.0 stays contract-first.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use ts_embed_vm::TsSchema;

use crate::{diagnostics, game};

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
    pub costumes: Vec<CostumeInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MovesetInfo {
    pub linkdata_file: String,
    pub entry: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeInfo {
    pub id: String,
    #[serde(alias = "display_name")]
    pub display_name: String,
    #[serde(alias = "asset_stem")]
    pub asset_stem: String,
    pub kind: String,
    pub confidence: u32,
    #[serde(alias = "matched_by")]
    pub matched_by: Vec<String>,
    pub assets: BTreeMap<String, Vec<CostumeAssetInfo>>,
    #[serde(default)]
    pub textures: Vec<CostumeTextureInfo>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeTextureInfo {
    pub part: String,
    pub usage: String,
    #[serde(alias = "usage_code")]
    pub usage_code: String,
    pub variant: Option<String>,
    pub name: String,
    pub hash: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CostumeAssetInfo {
    pub name: String,
    pub hash: String,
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

fn costumes_by_character() -> &'static BTreeMap<String, Vec<CostumeInfo>> {
    static COSTUMES: OnceLock<BTreeMap<String, Vec<CostumeInfo>>> = OnceLock::new();
    COSTUMES.get_or_init(|| match load_costume_bank() {
        Ok(costumes) => costumes,
        Err(error) => {
            diagnostics::write_log(format!("failed to load oppw4 costume data: {error}"));
            BTreeMap::new()
        }
    })
}

fn load_costume_bank() -> Result<BTreeMap<String, Vec<CostumeInfo>>, String> {
    let path = costume_data_candidates()
        .into_iter()
        .find(|path| path.is_file())
        .ok_or_else(|| "oppw4-data/costumes.generated.json not found".to_string())?;
    let source = std::fs::read_to_string(&path)
        .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
    serde_json::from_str::<Vec<GeneratedCharacterCostumes>>(&source)
        .map_err(|error| format!("failed to parse {}: {error}", path.display()))
        .map(|entries| {
            diagnostics::write_log(format!("loaded costume data from {}", path.display()));
            entries
                .into_iter()
                .map(|entry| (entry.character_id, entry.costumes))
                .collect()
        })
}

fn costume_data_candidates() -> Vec<PathBuf> {
    let context = game::context();
    let mut candidates = Vec::new();
    if let Some(plugin_root) = context.plugin_root {
        candidates.push(
            plugin_root
                .join("oppw4-data")
                .join("costumes.generated.json"),
        );
    }
    if let Some(game_root) = context.game_root {
        candidates.push(
            game_root
                .join("plugins")
                .join("sdk")
                .join("oppw4-data")
                .join("costumes.generated.json"),
        );
    }
    candidates.push(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("oppw4-data")
            .join("costumes.generated.json"),
    );
    candidates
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

#[derive(Debug, Deserialize)]
struct GeneratedCharacterCostumes {
    character_id: String,
    #[serde(default)]
    costumes: Vec<CostumeInfo>,
}

impl From<GeneratedCharacter> for CharacterInfo {
    fn from(value: GeneratedCharacter) -> Self {
        let costumes = costumes_by_character()
            .get(&value.canonical)
            .cloned()
            .unwrap_or_default();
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
            costumes,
        }
    }
}
