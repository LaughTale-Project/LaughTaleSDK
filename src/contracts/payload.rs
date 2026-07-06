use std::io::Read;

use crate::game;
use rustts::{
    HostContract, HostContractKind, HostFunction, NativeBytes, Schema, TsSchema, VmError,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayloadReadInput {
    pub payload: String,
}

#[derive(Clone, Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct PayloadInfo {
    pub payload: String,
    pub bytes: NativeBytes,
}

pub struct PayloadRead;

impl HostContract for PayloadRead {
    const NAME: &'static str = "payload.read";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["payload", "read"];

    fn schema() -> Schema {
        PayloadReadInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for PayloadRead {
    type Input = PayloadReadInput;
    type Output = PayloadInfo;

    fn output_schema() -> Schema {
        PayloadInfo::schema()
    }

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let source = game::resolve_mod_payload_source(&input.payload)
            .map_err(|reason| VmError::Execution { details: reason })?;
        let mut reader = source.open_reader().map_err(|error| VmError::Execution {
            details: format!("failed to open payload {}: {error}", input.payload),
        })?;
        let mut bytes = Vec::new();
        reader
            .read_to_end(&mut bytes)
            .map_err(|error| VmError::Execution {
                details: format!("failed to read payload {}: {error}", input.payload),
            })?;

        Ok(PayloadInfo {
            payload: input.payload,
            bytes: NativeBytes::new(bytes),
        })
    }
}
