use crate::rdb::{self, SkinProfile};
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
pub struct SkinListInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkinListOutput {
    pub profiles: Vec<SkinProfile>,
}

pub struct SkinList;

impl HostContract for SkinList {
    const NAME: &'static str = "skins.list";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["skins", "list"];

    fn schema() -> Schema {
        SkinListInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for SkinList {
    type Input = SkinListInput;
    type Output = SkinListOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(SkinListOutput {
            profiles: rdb::skin_profiles(),
        })
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkinActivateInput {
    pub profile_id: String,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct SkinActivateOutput {
    pub accepted: bool,
    pub profile_id: String,
    pub target_count: Option<usize>,
    pub reload_required: bool,
    pub reason: Option<String>,
}

pub struct SkinActivate;

impl HostContract for SkinActivate {
    const NAME: &'static str = "skins.activate";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["skins", "activate"];

    fn schema() -> Schema {
        SkinActivateInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for SkinActivate {
    type Input = SkinActivateInput;
    type Output = SkinActivateOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        match rdb::activate_skin_profile(&input.profile_id) {
            Ok(report) => Ok(SkinActivateOutput {
                accepted: true,
                profile_id: report.profile_id,
                target_count: Some(report.target_count),
                reload_required: true,
                reason: None,
            }),
            Err(reason) => Ok(SkinActivateOutput {
                accepted: false,
                profile_id: input.profile_id,
                target_count: None,
                reload_required: false,
                reason: Some(reason),
            }),
        }
    }
}
