use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

/// Grade values returned by OPPW4 rank helpers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
pub enum RankGrade {
    #[serde(rename = "D")]
    D,
    #[serde(rename = "C")]
    C,
    #[serde(rename = "B")]
    B,
    #[serde(rename = "A")]
    A,
    #[serde(rename = "S")]
    S,
    #[serde(rename = "S+")]
    SPlus,
}

impl RankGrade {
    pub(super) const fn slot(self) -> u8 {
        match self {
            Self::D => 0,
            Self::C => 1,
            Self::B => 2,
            Self::A => 3,
            Self::S => 4,
            Self::SPlus => 5,
        }
    }
}

/// Minimum custom point totals required for each non-D grade.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankRequirements {
    pub c: u64,
    pub b: u64,
    pub a: u64,
    pub s: u64,
    pub s_plus: u64,
}

impl RankRequirements {
    pub(super) fn validate(&self) -> Result<(), RankCounterError> {
        if self.c <= self.b && self.b <= self.a && self.a <= self.s && self.s <= self.s_plus {
            Ok(())
        } else {
            Err(RankCounterError::RequirementsNotOrdered)
        }
    }

    pub(super) fn grade(&self, points: u64) -> RankGrade {
        if points >= self.s_plus {
            RankGrade::SPlus
        } else if points >= self.s {
            RankGrade::S
        } else if points >= self.a {
            RankGrade::A
        } else if points >= self.b {
            RankGrade::B
        } else if points >= self.c {
            RankGrade::C
        } else {
            RankGrade::D
        }
    }
}

/// Opaque, serializable reference to one Rust-owned rank counter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterHandle {
    pub counter_id: u64,
    pub name: String,
}

/// Lifecycle phase of a rank counter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub enum RankCounterPhase {
    Idle,
    Active,
    Frozen,
}

/// Read-only state returned to TypeScript after counter operations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterSnapshot {
    pub counter: RankCounterHandle,
    pub phase: RankCounterPhase,
    pub mission_sequence: Option<u64>,
    pub value: u64,
    pub grade: Option<RankGrade>,
    pub requirements: Option<RankRequirements>,
    pub used_for_count: bool,
}

/// Failures exposed by the rank-counter domain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RankCounterError {
    InvalidCounterName { reason: &'static str },
    CounterIdExhausted,
    StateUnavailable,
    NoActiveMission,
    UnknownCounter { name: String },
    CounterFrozen,
    CounterNotActive,
    CounterValueOverflow,
    RequirementsNotOrdered,
    CountAlreadyControlled { name: String },
    HookSignatureNotFound,
    HookInstallationFailed { details: String },
}

impl fmt::Display for RankCounterError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCounterName { reason } => {
                write!(formatter, "invalid rank counter name: {reason}")
            }
            Self::CounterIdExhausted => formatter.write_str("rank counter id space exhausted"),
            Self::StateUnavailable => formatter.write_str("rank counter state is unavailable"),
            Self::NoActiveMission => formatter.write_str("rank counter requires an active mission"),
            Self::UnknownCounter { name } => write!(formatter, "unknown rank counter: {name}"),
            Self::CounterFrozen => {
                formatter.write_str("rank counter is frozen for the result phase")
            }
            Self::CounterNotActive => {
                formatter.write_str("rank counter is not active for the current mission")
            }
            Self::CounterValueOverflow => formatter.write_str("rank counter value overflow"),
            Self::RequirementsNotOrdered => {
                formatter.write_str("rank requirements must be ordered c <= b <= a <= s <= sPlus")
            }
            Self::CountAlreadyControlled { name } => write!(
                formatter,
                "mission count rank is already controlled by counter: {name}"
            ),
            Self::HookSignatureNotFound => {
                formatter.write_str("rank count helper signature not found")
            }
            Self::HookInstallationFailed { details } => {
                write!(formatter, "rank count hook installation failed: {details}")
            }
        }
    }
}

impl Error for RankCounterError {}
