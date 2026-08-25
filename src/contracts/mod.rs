//! OPPW4 host contracts exposed to TypeScript mods.

mod character;
mod costume;
mod dialogue;
mod difficulty;
mod fps;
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

pub use character::{CharacterFind, CharacterList};
pub use costume::{CostumeList, CostumeReplace};
pub use dialogue::{DialogueCurrent, DialogueDisable, DialogueSpeed};
pub use difficulty::{
    DifficultyChanged, DifficultyChangedPayload, DifficultyCurrent, DifficultySnapshot,
};
pub use fps::{FpsCurrent, FpsDisable, FpsSet};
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
        .typed_function::<FpsSet>()?
        .typed_function::<FpsDisable>()?
        .typed_function::<FpsCurrent>()?
        .typed_function::<DialogueSpeed>()?
        .typed_function::<DialogueDisable>()?
        .typed_function::<DialogueCurrent>()?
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
        .typed_callback::<GameTick>()?;
    Ok(())
}
