//! OPPW4 host contracts exposed to TypeScript mods.

mod character;
mod costume;
mod difficulty;
mod fx;
mod game;
mod log;
mod mission;
mod moveset;
mod overlay;
mod payload;
mod player;
mod rank;
mod rdb;
mod rewards;
mod skins;

pub use character::{CharacterFind, CharacterList};
pub use costume::{CostumeList, CostumeReplace};
pub use difficulty::{
    DifficultyChanged, DifficultyChangedPayload, DifficultyCurrent, DifficultySnapshot,
};
pub use fx::{FxAdd, FxClear, FxDisableAura, FxSetAura};
pub use game::{GameTick, GameTickPayload};
pub use log::LogInfo;
pub use mission::{
    MissionCurrent, MissionEnd, MissionEndPayload, MissionStart, MissionStartPayload,
};
pub use moveset::MovesetReplace;
pub use overlay::{OverlayActionEvent, OverlayRegisterTab, OverlayUnregisterTab};
pub use payload::PayloadRead;
pub use player::{PlayerCharacterChanged, PlayerCharacterChangedPayload, PlayerCurrent};
pub use rank::{
    RankCounterCreate, RankCounterCurrent, RankCounterUseRequirements, RankResult,
    RankResultPayload,
};
pub use rdb::RdbReplace;
pub use rewards::{RewardsGranted, RewardsGrantedPayload};
use rustts::{InMemoryHostContractRegistry, VmError};
pub use skins::{SkinActivate, SkinList};

/// Registers the first LTSDK-2.0 contract set in a `RustTS` registry.
pub fn register_ltsdk_contracts(registry: &InMemoryHostContractRegistry) -> Result<(), VmError> {
    registry
        .typed_function::<LogInfo>()?
        .typed_function::<CharacterFind>()?
        .typed_function::<CharacterList>()?
        .typed_function::<RdbReplace>()?
        .typed_function::<CostumeList>()?
        .typed_function::<CostumeReplace>()?
        .typed_function::<DifficultyCurrent>()?
        .typed_callback::<DifficultyChanged>()?
        .typed_function::<MovesetReplace>()?
        .typed_function::<PayloadRead>()?
        .typed_function::<FxAdd>()?
        .typed_function::<FxClear>()?
        .typed_function::<FxSetAura>()?
        .typed_function::<FxDisableAura>()?
        .typed_function::<PlayerCurrent>()?
        .typed_callback::<PlayerCharacterChanged>()?
        .typed_function::<MissionCurrent>()?
        .typed_callback::<MissionStart>()?
        .typed_callback::<MissionEnd>()?
        .typed_function::<RankCounterCreate>()?
        .typed_function::<RankCounterCurrent>()?
        .typed_function::<RankCounterUseRequirements>()?
        .typed_callback::<RankResult>()?
        .typed_callback::<RewardsGranted>()?
        .typed_function::<OverlayRegisterTab>()?
        .typed_function::<OverlayUnregisterTab>()?
        .typed_callback::<OverlayActionEvent>()?
        .typed_function::<SkinList>()?
        .typed_function::<SkinActivate>()?
        .typed_callback::<GameTick>()?;
    Ok(())
}
