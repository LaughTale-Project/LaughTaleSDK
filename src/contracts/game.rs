use rustts::{HostCallback, HostContract, HostContractKind, Schema, TsSchema};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct GameTickPayload {
    pub frame: u64,
    pub delta_seconds: f32,
}

pub struct GameTick;

impl HostContract for GameTick {
    const NAME: &'static str = "game.tick";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["game", "onTick"];

    fn schema() -> Schema {
        GameTickPayload::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for GameTick {
    type Payload = GameTickPayload;
}
