//! Mission-scoped custom rank counters.

mod hook;
mod state;
mod types;

pub use types::{
    RankCounterError, RankCounterHandle, RankCounterPhase, RankCounterSnapshot, RankGrade,
    RankRequirements,
};

use crate::mission::MissionSnapshot;

/// Creates a reusable counter handle.
///
/// # Errors
///
/// Returns [`RankCounterError::InvalidCounterName`] when `name` is empty, too
/// long, or contains characters that cannot be represented safely in logs and
/// generated TypeScript.
pub fn create_counter(name: String) -> Result<RankCounterHandle, RankCounterError> {
    state::create_counter(name)
}

/// Adds points to a counter in the active mission session.
///
/// # Errors
///
/// Returns an error when the handle is unknown, no mission is active, the
/// counter belongs to another session, or the addition would overflow.
pub fn add_points(
    handle: &RankCounterHandle,
    points: u64,
) -> Result<RankCounterSnapshot, RankCounterError> {
    state::add_points(handle, points)
}

/// Replaces the grade requirements of an active counter.
///
/// # Errors
///
/// Returns an error when the counter is unavailable for the current session or
/// the requirements are not ordered from C through S+.
pub fn set_requirements(
    handle: &RankCounterHandle,
    requirements: RankRequirements,
) -> Result<RankCounterSnapshot, RankCounterError> {
    state::set_requirements(handle, requirements)
}

/// Selects one counter as the source of the vanilla `count` rank criterion.
///
/// # Errors
///
/// Returns an error for invalid requirements, incompatible game builds, missing
/// mission state, invalid handles, or an existing count-counter conflict.
pub fn use_for_count(
    handle: &RankCounterHandle,
    requirements: RankRequirements,
) -> Result<RankCounterSnapshot, RankCounterError> {
    requirements.validate()?;
    hook::ensure_available()?;
    state::use_for_count(handle, requirements)
}

/// Returns the last known state of a counter.
///
/// # Errors
///
/// Returns [`RankCounterError::UnknownCounter`] for an invalid handle.
pub fn counter_snapshot(
    handle: &RankCounterHandle,
) -> Result<RankCounterSnapshot, RankCounterError> {
    state::counter_snapshot(handle)
}

/// Opens a new mission session and resets every existing counter.
pub fn begin_mission(mission: MissionSnapshot) {
    state::begin_mission(mission);
}

/// Freezes counters associated with the mission sequence being closed.
pub fn end_mission(sequence: u64) {
    state::end_mission(sequence);
}
