//! OPPW4 host contracts exposed to TypeScript mods.

mod character;
mod costume;
mod dialogue;
mod difficulty;
mod fps;
mod fx;
mod game;
mod koby;
mod log;
mod mission;
mod moveset;
mod overlay;
mod payload;
mod player;
mod rank;
mod rdb;
mod rewards;

use crate::nightly::{NightlyContract, NightlyFeatures};
pub use character::{CharacterFind, CharacterList};
pub use costume::{CostumeList, CostumeReplace};
pub use dialogue::{DialogueCurrent, DialogueDisable, DialogueSpeed};
pub use difficulty::{
    DifficultyChanged, DifficultyChangedPayload, DifficultyCurrent, DifficultySnapshot,
};
pub use fps::{FpsCurrent, FpsDisable, FpsSet};
pub use fx::{FxAdd, FxClear, FxDisableAura, FxSetAura};
pub use game::{GameTick, GameTickPayload};
pub use koby::{KobyCurrent, KobySetCharacter};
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
    register_ltsdk_contracts_with_features(registry, &NightlyFeatures::all_enabled())
}

pub fn register_ltsdk_contracts_with_features(
    registry: &InMemoryHostContractRegistry,
    nightly: &NightlyFeatures,
) -> Result<(), VmError> {
    registry
        .typed_function::<LogInfo>()?
        .typed_function::<CharacterFind>()?
        .typed_function::<CharacterList>()?
        .typed_function::<RdbReplace>()?
        .typed_function::<CostumeList>()?
        .typed_function::<CostumeReplace>()?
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
        .typed_callback::<GameTick>()?;

    macro_rules! nightly_function {
        ($contract:ty) => {
            if nightly.enabled(<$contract as NightlyContract>::NIGHTLY_FEATURE) {
                registry.typed_function::<$contract>()?;
            }
        };
    }
    macro_rules! nightly_callback {
        ($contract:ty) => {
            if nightly.enabled(<$contract as NightlyContract>::NIGHTLY_FEATURE) {
                registry.typed_callback::<$contract>()?;
            }
        };
    }

    nightly_function!(DifficultyCurrent);
    nightly_callback!(DifficultyChanged);
    nightly_function!(FxAdd);
    nightly_function!(FxClear);
    nightly_function!(FxSetAura);
    nightly_function!(FxDisableAura);
    nightly_function!(KobySetCharacter);
    nightly_function!(KobyCurrent);
    nightly_function!(MissionCurrent);
    nightly_callback!(MissionStart);
    nightly_callback!(MissionEnd);
    nightly_function!(RankCounterCreate);
    nightly_function!(RankCounterCurrent);
    nightly_function!(RankCounterUseRequirements);
    nightly_callback!(RankResult);
    nightly_callback!(RewardsGranted);
    nightly_function!(OverlayRegisterTab);
    nightly_function!(OverlayUnregisterTab);
    nightly_callback!(OverlayActionEvent);
    Ok(())
}
