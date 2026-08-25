use crate::fps;
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
pub struct FpsSetInput {
    pub fps: u32,
}

#[derive(Debug, Deserialize, TsSchema)]
pub struct FpsDisableInput {}

#[derive(Debug, Deserialize, TsSchema)]
pub struct FpsCurrentInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FpsOutput {
    pub accepted: bool,
    pub enabled: bool,
    pub fps: Option<u32>,
    pub patch_count: usize,
    pub reason: Option<String>,
}

pub struct FpsSet;

impl HostContract for FpsSet {
    const NAME: &'static str = "fps.set";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fps", "set"];

    fn schema() -> Schema {
        FpsSetInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FpsSet {
    type Input = FpsSetInput;
    type Output = FpsOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        match fps::set(input.fps) {
            Ok(report) => Ok(to_output(report)),
            Err(reason) => Ok(rejected(reason)),
        }
    }
}

pub struct FpsDisable;

impl HostContract for FpsDisable {
    const NAME: &'static str = "fps.disable";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fps", "disable"];

    fn schema() -> Schema {
        FpsDisableInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FpsDisable {
    type Input = FpsDisableInput;
    type Output = FpsOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        match fps::disable() {
            Ok(report) => Ok(to_output(report)),
            Err(reason) => Ok(rejected(reason)),
        }
    }
}

pub struct FpsCurrent;

impl HostContract for FpsCurrent {
    const NAME: &'static str = "fps.current";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fps", "current"];

    fn schema() -> Schema {
        FpsCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FpsCurrent {
    type Input = FpsCurrentInput;
    type Output = FpsOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(to_output(fps::current()))
    }
}

fn to_output(report: fps::FpsReport) -> FpsOutput {
    FpsOutput {
        accepted: true,
        enabled: report.enabled,
        fps: report.fps,
        patch_count: report.patch_count,
        reason: None,
    }
}

fn rejected(reason: String) -> FpsOutput {
    FpsOutput {
        accepted: false,
        enabled: false,
        fps: None,
        patch_count: 0,
        reason: Some(reason),
    }
}
