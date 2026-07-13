use serde::{Deserialize, Serialize};

/// Public OPPW4 mission families currently identified in runtime memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub enum MissionMode {
    Story,
    FreeLog,
    TreasureLog,
}

impl MissionMode {
    pub(super) fn from_raw(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Story),
            1 => Some(Self::FreeLog),
            2 => Some(Self::TreasureLog),
            _ => None,
        }
    }
}

/// Difficulty ids used by the four vanilla game slots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub enum DifficultyId {
    Easy,
    Normal,
    Hard,
    SuperHard,
    Unknown,
}

impl DifficultyId {
    pub(super) fn from_raw(value: u8) -> Self {
        match value {
            0 => Self::Easy,
            1 => Self::Normal,
            2 => Self::Hard,
            3 => Self::SuperHard,
            _ => Self::Unknown,
        }
    }
}

/// Immutable mission context shared by mission and rank contracts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct MissionSnapshot {
    pub sequence: u64,
    pub id: String,
    pub runtime_id: u16,
    pub mode: MissionMode,
    pub difficulty: DifficultyId,
}

/// Start/end transition emitted by the mission state machine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MissionTransition {
    Started(MissionSnapshot),
    DifficultyChanged {
        mission: MissionSnapshot,
        previous: DifficultyId,
        current: DifficultyId,
    },
    Ended(MissionSnapshot),
}
