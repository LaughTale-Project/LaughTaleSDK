//! OPPW4 host contracts exposed to TypeScript mods.

mod character;
mod costume;
mod fx;
mod game;
mod log;
mod moveset;
mod payload;
mod player;
mod rdb;

pub use character::{CharacterFind, CharacterList};
pub use costume::{CostumeList, CostumeReplace};
pub use fx::{FxAdd, FxClear, FxDisableAura, FxSetAura};
pub use game::{GameTick, GameTickPayload};
pub use log::LogInfo;
pub use moveset::MovesetReplace;
pub use payload::PayloadRead;
pub use player::{PlayerCharacterChanged, PlayerCharacterChangedPayload, PlayerCurrent};
pub use rdb::RdbReplace;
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
        .typed_function::<MovesetReplace>()?
        .typed_function::<PayloadRead>()?
        .typed_function::<FxAdd>()?
        .typed_function::<FxClear>()?
        .typed_function::<FxSetAura>()?
        .typed_function::<FxDisableAura>()?
        .typed_function::<PlayerCurrent>()?
        .typed_callback::<PlayerCharacterChanged>()?
        .typed_callback::<GameTick>()?;
    Ok(())
}
