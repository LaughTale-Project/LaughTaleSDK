use ltsdk_macros::nightly;
use rustts::{HostCallback, HostContract, HostContractKind, Schema, TsSchema};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RewardsGrantedPayload {
    pub rewards: crate::rewards::RewardsSnapshot,
}

#[nightly(feature = "rewards")]
pub struct RewardsGranted;

impl HostContract for RewardsGranted {
    const NAME: &'static str = "rewards.granted";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["rewards", "onGranted"];

    fn schema() -> Schema {
        RewardsGrantedPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for RewardsGranted {
    type Payload = RewardsGrantedPayload;
}
