use ltsdk_macros::nightly;
use rustts::{
    HostCallback, HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError,
};
use serde::{Deserialize, Serialize};

use crate::rank::{
    self, RankCounterHandle, RankCounterKind, RankCounterSnapshot, RankCounterSource,
    RankRequirements,
};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterCreateInput {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: RankCounterKind,
    #[serde(default)]
    pub source: RankCounterSource,
}

#[nightly(feature = "rank")]
pub struct RankCounterCreate;

impl HostContract for RankCounterCreate {
    const NAME: &'static str = "rank.createCounter";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "createCounter"];

    fn schema() -> Schema {
        RankCounterCreateInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RankCounterCreate {
    type Input = RankCounterCreateInput;
    type Output = RankCounterHandle;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        rank::create_counter(input.name, input.kind, input.source).map_err(|error| {
            VmError::Execution {
                details: error.to_string(),
            }
        })
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterRequirementsInput {
    pub counter: RankCounterHandle,
    pub requirements: RankRequirements,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterMutationOutput {
    pub accepted: bool,
    pub counter: RankCounterHandle,
    pub snapshot: Option<RankCounterSnapshot>,
    pub reason: Option<String>,
}

#[nightly(feature = "rank")]
pub struct RankCounterUseRequirements;

impl HostContract for RankCounterUseRequirements {
    const NAME: &'static str = "rank.counter.useRequirements";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "counter", "useRequirements"];

    fn schema() -> Schema {
        RankCounterRequirementsInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RankCounterUseRequirements {
    type Input = RankCounterRequirementsInput;
    type Output = RankCounterMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(mutation_output(
            input.counter.clone(),
            rank::use_requirements(&input.counter, input.requirements),
        ))
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterCurrentInput {
    pub counter: RankCounterHandle,
}

#[nightly(feature = "rank")]
pub struct RankCounterCurrent;

impl HostContract for RankCounterCurrent {
    const NAME: &'static str = "rank.counter.current";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "counter", "current"];

    fn schema() -> Schema {
        RankCounterCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RankCounterCurrent {
    type Input = RankCounterCurrentInput;
    type Output = RankCounterMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(mutation_output(
            input.counter.clone(),
            rank::counter_snapshot(&input.counter),
        ))
    }
}

fn mutation_output(
    counter: RankCounterHandle,
    result: Result<RankCounterSnapshot, rank::RankCounterError>,
) -> RankCounterMutationOutput {
    match result {
        Ok(snapshot) => RankCounterMutationOutput {
            accepted: true,
            counter,
            snapshot: Some(snapshot),
            reason: None,
        },
        Err(error) => RankCounterMutationOutput {
            accepted: false,
            counter,
            snapshot: None,
            reason: Some(error.to_string()),
        },
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankResultPayload {
    pub result: crate::result::MissionResultSnapshot,
}

#[nightly(feature = "rank")]
pub struct RankResult;

impl HostContract for RankResult {
    const NAME: &'static str = "rank.result";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "onResult"];

    fn schema() -> Schema {
        RankResultPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for RankResult {
    type Payload = RankResultPayload;
}
