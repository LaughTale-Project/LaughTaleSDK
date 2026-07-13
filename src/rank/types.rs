use std::error::Error;
use std::fmt;

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub enum RankCounterKind {
    Count,
    Time,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub enum RankCounterSource {
    #[default]
    Vanilla,
}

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
    #[cfg(any(windows, test))]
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

/// Grade boundaries for one vanilla rank criterion.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankRequirements {
    pub c: f64,
    pub b: f64,
    pub a: f64,
    pub s: f64,
    pub s_plus: f64,
}

impl RankRequirements {
    pub fn validate(&self, kind: RankCounterKind) -> Result<(), RankCounterError> {
        if ![self.c, self.b, self.a, self.s, self.s_plus]
            .into_iter()
            .all(|value| value.is_finite() && value >= 0.0)
        {
            return Err(RankCounterError::RequirementsNotFinite);
        }

        let ordered = match kind {
            RankCounterKind::Count => {
                self.c <= self.b && self.b <= self.a && self.a <= self.s && self.s <= self.s_plus
            }
            RankCounterKind::Time => {
                self.c >= self.b && self.b >= self.a && self.a >= self.s && self.s >= self.s_plus
            }
        };
        ordered
            .then_some(())
            .ok_or(RankCounterError::RequirementsNotOrdered { kind })
    }

    #[must_use]
    pub fn grade(&self, kind: RankCounterKind, value: f64) -> RankGrade {
        match kind {
            RankCounterKind::Count => grade_count(self, value),
            RankCounterKind::Time => grade_time(self, value),
        }
    }

    pub(super) fn values(&self) -> [f64; 5] {
        [self.c, self.b, self.a, self.s, self.s_plus]
    }
}

fn grade_count(requirements: &RankRequirements, value: f64) -> RankGrade {
    if value >= requirements.s_plus {
        RankGrade::SPlus
    } else if value >= requirements.s {
        RankGrade::S
    } else if value >= requirements.a {
        RankGrade::A
    } else if value >= requirements.b {
        RankGrade::B
    } else if value >= requirements.c {
        RankGrade::C
    } else {
        RankGrade::D
    }
}

fn grade_time(requirements: &RankRequirements, value: f64) -> RankGrade {
    if value <= requirements.s_plus {
        RankGrade::SPlus
    } else if value <= requirements.s {
        RankGrade::S
    } else if value <= requirements.a {
        RankGrade::A
    } else if value <= requirements.b {
        RankGrade::B
    } else if value <= requirements.c {
        RankGrade::C
    } else {
        RankGrade::D
    }
}

/// Opaque, serializable reference to one Rust-owned rank counter.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterHandle {
    pub counter_id: u64,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: RankCounterKind,
    pub source: RankCounterSource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub enum RankCounterPhase {
    Idle,
    Active,
    Frozen,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct RankCounterSnapshot {
    pub counter: RankCounterHandle,
    pub phase: RankCounterPhase,
    pub mission_sequence: Option<u64>,
    pub requirements: Option<RankRequirements>,
    pub in_use: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum RankCounterError {
    InvalidCounterName {
        reason: &'static str,
    },
    CounterIdExhausted,
    StateUnavailable,
    NoActiveMission,
    UnknownCounter {
        name: String,
    },
    CounterFrozen,
    CounterNotActive,
    RequirementsNotFinite,
    RequirementsNotOrdered {
        kind: RankCounterKind,
    },
    CriterionAlreadyControlled {
        kind: RankCounterKind,
        name: String,
    },
    HookSignatureNotFound {
        kind: RankCounterKind,
    },
    HookInstallationFailed {
        kind: RankCounterKind,
        details: String,
    },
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
            Self::RequirementsNotFinite => {
                formatter.write_str("rank requirements must be finite non-negative numbers")
            }
            Self::RequirementsNotOrdered {
                kind: RankCounterKind::Count,
            } => {
                formatter.write_str("count requirements must be ordered c <= b <= a <= s <= sPlus")
            }
            Self::RequirementsNotOrdered {
                kind: RankCounterKind::Time,
            } => formatter.write_str("time requirements must be ordered c >= b >= a >= s >= sPlus"),
            Self::CriterionAlreadyControlled { kind, name } => {
                write!(
                    formatter,
                    "mission {kind:?} rank is already controlled by counter: {name}"
                )
            }
            Self::HookSignatureNotFound { kind } => {
                write!(formatter, "rank {kind:?} helper signature not found")
            }
            Self::HookInstallationFailed { kind, details } => {
                write!(
                    formatter,
                    "rank {kind:?} hook installation failed: {details}"
                )
            }
        }
    }
}

impl Error for RankCounterError {}
