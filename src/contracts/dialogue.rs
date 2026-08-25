use crate::dialogue;
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
pub struct DialogueSpeedInput {
    pub speed: f32,
}

#[derive(Debug, Deserialize, TsSchema)]
pub struct DialogueDisableInput {}

#[derive(Debug, Deserialize, TsSchema)]
pub struct DialogueCurrentInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct DialogueOutput {
    pub accepted: bool,
    pub enabled: bool,
    pub speed: Option<f32>,
    pub patch_count: usize,
    pub reason: Option<String>,
}

pub struct DialogueSpeed;

impl HostContract for DialogueSpeed {
    const NAME: &'static str = "dialogue.speed";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["dialogue", "speed"];

    fn schema() -> Schema {
        DialogueSpeedInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for DialogueSpeed {
    type Input = DialogueSpeedInput;
    type Output = DialogueOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        match dialogue::set_speed(input.speed) {
            Ok(report) => Ok(to_output(report)),
            Err(reason) => Ok(rejected(reason)),
        }
    }
}

pub struct DialogueDisable;

impl HostContract for DialogueDisable {
    const NAME: &'static str = "dialogue.disable";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["dialogue", "disable"];

    fn schema() -> Schema {
        DialogueDisableInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for DialogueDisable {
    type Input = DialogueDisableInput;
    type Output = DialogueOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        match dialogue::disable() {
            Ok(report) => Ok(to_output(report)),
            Err(reason) => Ok(rejected(reason)),
        }
    }
}

pub struct DialogueCurrent;

impl HostContract for DialogueCurrent {
    const NAME: &'static str = "dialogue.current";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["dialogue", "current"];

    fn schema() -> Schema {
        DialogueCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for DialogueCurrent {
    type Input = DialogueCurrentInput;
    type Output = DialogueOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(to_output(dialogue::current()))
    }
}

fn to_output(report: dialogue::DialogueReport) -> DialogueOutput {
    DialogueOutput {
        accepted: true,
        enabled: report.enabled,
        speed: report.speed,
        patch_count: report.patch_count,
        reason: None,
    }
}

fn rejected(reason: String) -> DialogueOutput {
    DialogueOutput {
        accepted: false,
        enabled: false,
        speed: None,
        patch_count: 0,
        reason: Some(reason),
    }
}
