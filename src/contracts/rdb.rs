use crate::{diagnostics, game, rdb};
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RdbReplaceInput {
    pub target: String,
    pub payload: String,
}

#[derive(Clone, Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RdbReplaceOutput {
    pub accepted: bool,
    pub target: String,
    pub payload: String,
    pub target_hash: Option<String>,
    pub payload_size: Option<u64>,
    pub patch_count: Option<usize>,
    pub reason: Option<String>,
}

pub struct RdbReplace;

impl HostContract for RdbReplace {
    const NAME: &'static str = "rdb.replace";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rdb", "replace"];

    fn schema() -> Schema {
        RdbReplaceInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for RdbReplace {
    type Input = RdbReplaceInput;
    type Output = RdbReplaceOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        Ok(replace_rdb_target(
            "ltsdk2.rdb",
            input.target,
            input.payload,
        ))
    }
}

pub(crate) fn replace_rdb_target(
    plugin_id: &str,
    target: String,
    payload: String,
) -> RdbReplaceOutput {
    let payload_source = match game::resolve_mod_payload_source(&payload) {
        Ok(path) => path,
        Err(reason) => {
            diagnostics::write_log(format!(
                "rdb.replace rejected target={} payload={} reason={reason}",
                target, payload
            ));
            return RdbReplaceOutput {
                accepted: false,
                target,
                payload,
                target_hash: None,
                payload_size: None,
                patch_count: None,
                reason: Some(reason),
            };
        }
    };

    match rdb::replace_source(plugin_id, &target, payload_source.clone()) {
        Ok(report) => {
            diagnostics::write_log(format!(
                "rdb.replace accepted target={} hash=0x{:08x} payload={} bytes={} patches={}",
                report.target_name,
                report.target_hash,
                payload_source,
                report.payload_size,
                report.patch_count
            ));
            RdbReplaceOutput {
                accepted: true,
                target: report.target_name,
                payload,
                target_hash: Some(format!("0x{:08x}", report.target_hash)),
                payload_size: Some(report.payload_size),
                patch_count: Some(report.patch_count),
                reason: None,
            }
        }
        Err(reason) => {
            diagnostics::write_log(format!(
                "rdb.replace rejected target={} payload={} reason={reason}",
                target, payload
            ));
            RdbReplaceOutput {
                accepted: false,
                target,
                payload,
                target_hash: None,
                payload_size: None,
                patch_count: None,
                reason: Some(reason),
            }
        }
    }
}

pub(crate) fn validate_rdb_target(
    plugin_id: &str,
    target: &str,
    payload: &str,
) -> Result<(), Box<RdbReplaceOutput>> {
    let payload_source = match game::resolve_mod_payload_source(payload) {
        Ok(path) => path,
        Err(reason) => {
            diagnostics::write_log(format!(
                "rdb.replace rejected target={} payload={} reason={reason}",
                target, payload
            ));
            return Err(Box::new(RdbReplaceOutput {
                accepted: false,
                target: target.to_string(),
                payload: payload.to_string(),
                target_hash: None,
                payload_size: None,
                patch_count: None,
                reason: Some(reason),
            }));
        }
    };

    if let Err(reason) = rdb::validate_source_replacement(plugin_id, target, payload_source) {
        diagnostics::write_log(format!(
            "rdb.replace rejected target={} payload={} reason={reason}",
            target, payload
        ));
        return Err(Box::new(RdbReplaceOutput {
            accepted: false,
            target: target.to_string(),
            payload: payload.to_string(),
            target_hash: None,
            payload_size: None,
            patch_count: None,
            reason: Some(reason),
        }));
    }

    Ok(())
}
