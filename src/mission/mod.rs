//! Runtime mission snapshots and lifecycle transitions.

mod memory;
mod state;
mod types;

pub use types::{DifficultyId, MissionMode, MissionSnapshot, MissionTransition};

use std::error::Error;
use std::fmt;

/// Failure produced while refreshing the current mission from game memory.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MissionRefreshError {
    StateUnavailable,
    AddressOverflow { field: &'static str },
    ReadFailed { address: usize, code: i32 },
}

impl fmt::Display for MissionRefreshError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::StateUnavailable => formatter.write_str("mission state is unavailable"),
            Self::AddressOverflow { field } => {
                write!(
                    formatter,
                    "mission address overflow while resolving {field}"
                )
            }
            Self::ReadFailed { address, code } => {
                write!(
                    formatter,
                    "mission memory read failed address=0x{address:x} code={code}"
                )
            }
        }
    }
}

impl Error for MissionRefreshError {}

/// Returns the current mission snapshot, if the game is inside a recognized
/// mission mode.
#[must_use]
pub fn current() -> Option<MissionSnapshot> {
    state::current()
}

/// Observes game memory and returns lifecycle transitions since the last call.
///
/// Missing host memory providers or a null game-state chain represent an idle
/// game and therefore return an empty/ended observation, not an error.
///
/// # Errors
///
/// Returns [`MissionRefreshError`] when address calculation, memory access, or
/// the process-wide mission state fails.
pub fn refresh_from_game() -> Result<Vec<MissionTransition>, MissionRefreshError> {
    state::update_observed(memory::read_current_mission()?)
}

#[cfg(test)]
pub(crate) fn reset_for_test() {
    state::reset_for_test();
}

#[cfg(test)]
pub(crate) fn start_for_test(
    runtime_id: u16,
    mode: MissionMode,
    difficulty: DifficultyId,
) -> Result<Vec<MissionTransition>, MissionRefreshError> {
    state::update_observed(Some(state::ObservedMission {
        runtime_id,
        mode,
        difficulty,
    }))
}

#[cfg(test)]
pub(crate) fn end_for_test() -> Result<Vec<MissionTransition>, MissionRefreshError> {
    state::update_observed(None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mission_transitions_increment_sequence_and_track_difficulty() {
        reset_for_test();
        let started =
            start_for_test(35, MissionMode::FreeLog, DifficultyId::Normal).expect("start mission");
        assert!(matches!(
            started.as_slice(),
            [MissionTransition::Started(_)]
        ));
        assert_eq!(current().expect("active mission").id, "mission_0035");

        let changed =
            start_for_test(35, MissionMode::FreeLog, DifficultyId::Hard).expect("update mission");
        assert!(matches!(
            changed.as_slice(),
            [MissionTransition::DifficultyChanged {
                previous: DifficultyId::Normal,
                current: DifficultyId::Hard,
                ..
            }]
        ));
        assert_eq!(
            current().expect("updated mission").difficulty,
            DifficultyId::Hard
        );

        let ended = end_for_test().expect("end mission");
        assert!(matches!(ended.as_slice(), [MissionTransition::Ended(_)]));
        assert!(current().is_none());
    }
}
