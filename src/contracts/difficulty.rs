use ltsdk_macros::nightly;
use rustts::{
    HostCallback, HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError,
};
use serde::{Deserialize, Serialize};

use crate::mission::{self, DifficultyId, MissionSnapshot};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct DifficultyCurrentInput {}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct DifficultySnapshot {
    pub difficulty: DifficultyId,
    pub mission: MissionSnapshot,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct DifficultyCurrentOutput {
    pub current: Option<DifficultySnapshot>,
}

#[nightly(feature = "difficulty")]
pub struct DifficultyCurrent;

impl HostContract for DifficultyCurrent {
    const NAME: &'static str = "difficulty.current";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["difficulty", "current"];

    fn schema() -> Schema {
        DifficultyCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for DifficultyCurrent {
    type Input = DifficultyCurrentInput;
    type Output = DifficultyCurrentOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(DifficultyCurrentOutput {
            current: mission::current().map(|mission| DifficultySnapshot {
                difficulty: mission.difficulty,
                mission,
            }),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct DifficultyChangedPayload {
    pub mission: MissionSnapshot,
    pub previous: DifficultyId,
    pub current: DifficultyId,
}

#[nightly(feature = "difficulty")]
pub struct DifficultyChanged;

impl HostContract for DifficultyChanged {
    const NAME: &'static str = "difficulty.changed";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["difficulty", "onChanged"];

    fn schema() -> Schema {
        DifficultyChangedPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for DifficultyChanged {
    type Payload = DifficultyChangedPayload;
}
