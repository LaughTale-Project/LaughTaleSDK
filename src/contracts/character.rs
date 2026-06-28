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
pub struct CharacterListInput {}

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

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(CharacterListOutput {
            characters: characters(),
        })
    }
}
