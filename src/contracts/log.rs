use serde::{Deserialize, Serialize};
use ts_embed_vm::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};

use crate::diagnostics;

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct LogInfoInput {
    pub message: String,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct LogInfoOutput {
    pub accepted: bool,
}

pub struct LogInfo;

impl HostContract for LogInfo {
    const NAME: &'static str = "log.info";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["log", "info"];

    fn schema() -> Schema {
        LogInfoInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for LogInfo {
    type Input = LogInfoInput;
    type Output = LogInfoOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        diagnostics::write_log(format!("script log.info: {}", input.message));
        println!("[LTSDK] {}", input.message);
        Ok(LogInfoOutput { accepted: true })
    }
}
