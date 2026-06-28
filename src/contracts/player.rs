use crate::data::{CharacterInfo, find_character};
use serde::{Deserialize, Serialize};
use ts_embed_vm::{
    HostCallback, HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCharacterSnapshot {
    pub slot: u8,
    pub character: Option<CharacterInfo>,
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCurrentInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCurrentOutput {
    pub current: PlayerCharacterSnapshot,
}

pub struct PlayerCurrent;

impl HostContract for PlayerCurrent {
    const NAME: &'static str = "player.current";

    fn schema() -> Schema {
        PlayerCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for PlayerCurrent {
    type Input = PlayerCurrentInput;
    type Output = PlayerCurrentOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(PlayerCurrentOutput {
            current: PlayerCharacterSnapshot {
                slot: 0,
                character: find_character("zoro"),
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCharacterChangedPayload {
    pub previous_character_id: Option<String>,
    pub current_character_id: String,
    pub slot: u8,
}

pub struct PlayerCharacterChanged;

impl HostContract for PlayerCharacterChanged {
    const NAME: &'static str = "player.characterChanged";

    fn schema() -> Schema {
        PlayerCharacterChangedPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for PlayerCharacterChanged {
    type Payload = PlayerCharacterChangedPayload;
}
