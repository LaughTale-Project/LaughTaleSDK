//! Mission-scoped vanilla rank counters.

mod hook;
mod state;
mod types;

pub use types::{
    RankCounterError, RankCounterHandle, RankCounterKind, RankCounterPhase, RankCounterSnapshot,
    RankCounterSource, RankGrade, RankRequirements,
};

use crate::mission::MissionSnapshot;

pub fn create_counter(
    name: String,
    kind: RankCounterKind,
    source: RankCounterSource,
) -> Result<RankCounterHandle, RankCounterError> {
    state::create_counter(name, kind, source)
}

pub fn use_requirements(
    handle: &RankCounterHandle,
    requirements: RankRequirements,
) -> Result<RankCounterSnapshot, RankCounterError> {
    hook::ensure_available()?;
    state::use_requirements(handle, requirements)
}

pub fn counter_snapshot(
    handle: &RankCounterHandle,
) -> Result<RankCounterSnapshot, RankCounterError> {
    state::counter_snapshot(handle)
}

pub fn begin_mission(mission: MissionSnapshot) {
    state::begin_mission(mission);
}

pub fn end_mission(sequence: u64) {
    state::end_mission(sequence);
}
