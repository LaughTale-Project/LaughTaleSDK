use crate::data::{CharacterInfo, characters, find_character};
use serde::{Deserialize, Serialize};
use ts_embed_vm::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterFindInput {
    pub id: String,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterFindOutput {
    pub character: Option<CharacterInfo>,
}

pub struct CharacterFind;

impl HostContract for CharacterFind {
    const NAME: &'static str = "character.find";

    fn schema() -> Schema {
        CharacterFindInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for CharacterFind {
    type Input = CharacterFindInput;
    type Output = CharacterFindOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(CharacterFindOutput {
            character: find_character(&input.id),
        })
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterListInput {
    #[serde(default)]
    pub playable_only: bool,
    #[serde(default)]
    pub with_movesets_only: bool,
    #[serde(default)]
    pub query: Option<String>,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct CharacterListOutput {
    pub characters: Vec<CharacterInfo>,
}

pub struct CharacterList;

impl HostContract for CharacterList {
    const NAME: &'static str = "character.list";

    fn schema() -> Schema {
        CharacterListInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for CharacterList {
    type Input = CharacterListInput;
    type Output = CharacterListOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let query = input.query.map(|value| value.trim().to_ascii_lowercase());
        let characters = characters()
            .into_iter()
            .filter(|character| !input.playable_only || character.playable_id.is_some())
            .filter(|character| !input.with_movesets_only || character.moveset.is_some())
            .filter(|character| {
                let Some(query) = query.as_deref() else {
                    return true;
                };
                character.id.contains(query)
                    || character.display_name.to_ascii_lowercase().contains(query)
                    || character
                        .aliases
                        .iter()
                        .any(|alias| alias.to_ascii_lowercase().contains(query))
            })
            .collect();
        Ok(CharacterListOutput { characters })
    }
}
