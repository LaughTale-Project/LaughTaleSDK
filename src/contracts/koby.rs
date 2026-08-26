use crate::koby;
use ltsdk_macros::nightly;
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct KobySetCharacterInput {
    pub character_id: u32,
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct KobyCurrentInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct KobyOutput {
    pub accepted: bool,
    pub enabled: bool,
    pub character_id: Option<u32>,
    pub floor: Option<u32>,
    pub patch_count: usize,
    pub reason: Option<String>,
}

#[nightly(feature = "koby")]
pub struct KobySetCharacter;

impl HostContract for KobySetCharacter {
    const NAME: &'static str = "koby.setCharacter";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["koby", "setCharacter"];

    fn schema() -> Schema {
        KobySetCharacterInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for KobySetCharacter {
    type Input = KobySetCharacterInput;
    type Output = KobyOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        match koby::set_character(input.character_id) {
            Ok(report) => Ok(to_output(report)),
            Err(reason) => Ok(rejected(reason)),
        }
    }
}

#[nightly(feature = "koby")]
pub struct KobyCurrent;

impl HostContract for KobyCurrent {
    const NAME: &'static str = "koby.current";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["koby", "current"];

    fn schema() -> Schema {
        KobyCurrentInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for KobyCurrent {
    type Input = KobyCurrentInput;
    type Output = KobyOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(to_output(koby::current()))
    }
}

fn to_output(report: koby::KobyReport) -> KobyOutput {
    KobyOutput {
        accepted: true,
        enabled: report.enabled,
        character_id: report.character_id,
        floor: report.floor,
        patch_count: report.patch_count,
        reason: None,
    }
}

fn rejected(reason: String) -> KobyOutput {
    KobyOutput {
        accepted: false,
        enabled: false,
        character_id: None,
        floor: None,
        patch_count: 0,
        reason: Some(reason),
    }
}
