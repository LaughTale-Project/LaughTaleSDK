use crate::data::{CharacterInfo, find_character_by_runtime_id};
use crate::game;
use serde::{Deserialize, Serialize};
use ts_embed_vm::{
    HostCallback, HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCharacterSnapshot {
    pub slot: u8,
    pub runtime_id: Option<u32>,
    pub sequence: u64,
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
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["player", "current"];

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
        let Some(active) = game::active_character() else {
            return Ok(PlayerCurrentOutput {
                current: PlayerCharacterSnapshot {
                    slot: 0,
                    runtime_id: None,
                    sequence: 0,
                    character: None,
                },
            });
        };
        let runtime_id = u32::from(active.runtime_id);
        Ok(PlayerCurrentOutput {
            current: PlayerCharacterSnapshot {
                slot: active.local_player.try_into().unwrap_or(u8::MAX),
                runtime_id: Some(runtime_id),
                sequence: active.sequence,
                character: find_character_by_runtime_id(runtime_id),
            },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PlayerCharacterChangedPayload {
    pub id: String,
    pub previous_character_id: Option<String>,
    pub current_character_id: String,
    pub slot: u8,
}

pub struct PlayerCharacterChanged;

impl HostContract for PlayerCharacterChanged {
    const NAME: &'static str = "player.characterChanged";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["player", "onCharacterChanged"];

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
