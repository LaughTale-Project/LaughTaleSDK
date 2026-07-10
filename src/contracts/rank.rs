use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

use crate::rank::{self, RankCounterHandle, RankCounterSnapshot, RankRequirements};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterCreateInput {
    pub name: String,
}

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
        rank::create_counter(input.name).map_err(|error| VmError::Execution {
            details: error.to_string(),
        })
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterAddInput {
    pub counter: RankCounterHandle,
    pub points: u64,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterMutationOutput {
    pub accepted: bool,
    pub counter: RankCounterHandle,
    pub snapshot: Option<RankCounterSnapshot>,
    pub reason: Option<String>,
}

pub struct RankCounterAdd;

impl HostContract for RankCounterAdd {
    const NAME: &'static str = "rank.counter.add";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "counter", "add"];

    fn schema() -> Schema {
        RankCounterAddInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RankCounterAdd {
    type Input = RankCounterAddInput;
    type Output = RankCounterMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(mutation_output(
            input.counter.clone(),
            rank::add_points(&input.counter, input.points),
        ))
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterRequirementsInput {
    pub counter: RankCounterHandle,
    pub requirements: RankRequirements,
}

pub struct RankCounterSetRequirements;

impl HostContract for RankCounterSetRequirements {
    const NAME: &'static str = "rank.counter.setRequirements";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "counter", "setRequirements"];

    fn schema() -> Schema {
        RankCounterRequirementsInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RankCounterSetRequirements {
    type Input = RankCounterRequirementsInput;
    type Output = RankCounterMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(mutation_output(
            input.counter.clone(),
            rank::set_requirements(&input.counter, input.requirements),
        ))
    }
}

pub struct RankCounterUseForCount;

impl HostContract for RankCounterUseForCount {
    const NAME: &'static str = "rank.counter.useForCount";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rank", "counter", "useForCount"];

    fn schema() -> Schema {
        RankCounterRequirementsInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RankCounterUseForCount {
    type Input = RankCounterRequirementsInput;
    type Output = RankCounterMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(mutation_output(
            input.counter.clone(),
            rank::use_for_count(&input.counter, input.requirements),
        ))
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterCurrentInput {
    pub counter: RankCounterHandle,
}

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
