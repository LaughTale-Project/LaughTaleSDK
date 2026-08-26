use ltsdk_macros::nightly;
use rustts::{
    HostCallback, HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError,
};
use serde::{Deserialize, Serialize};

use crate::mission::{self, MissionSnapshot};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissionCurrentInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissionCurrentOutput {
    pub current: Option<MissionSnapshot>,
}

#[nightly(feature = "mission")]
pub struct MissionCurrent;

impl HostContract for MissionCurrent {
    const NAME: &'static str = "mission.current";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["mission", "current"];

    fn schema() -> Schema {
        MissionCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for MissionCurrent {
    type Input = MissionCurrentInput;
    type Output = MissionCurrentOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(MissionCurrentOutput {
            current: mission::current(),
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissionStartPayload {
    pub mission: MissionSnapshot,
}

#[nightly(feature = "mission")]
pub struct MissionStart;

impl HostContract for MissionStart {
    const NAME: &'static str = "mission.start";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["mission", "onStart"];

    fn schema() -> Schema {
        MissionStartPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for MissionStart {
    type Payload = MissionStartPayload;
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissionEndPayload {
    pub mission: MissionSnapshot,
}

#[nightly(feature = "mission")]
pub struct MissionEnd;

impl HostContract for MissionEnd {
    const NAME: &'static str = "mission.end";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["mission", "onEnd"];

    fn schema() -> Schema {
        MissionEndPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for MissionEnd {
    type Payload = MissionEndPayload;
}
