use std::ffi::c_void;

use crate::game;

use super::state::ObservedMission;
use super::{DifficultyId, MissionMode, MissionRefreshError};

const GLOBAL_ROOT_RVA: usize = 0x1eba750;
const GLOBAL_OWNER_OFFSET: usize = 0x18;
const GLOBAL_STATE_OFFSET: usize = 0x28;
const MISSION_ID_OFFSET: usize = 0x1d750;
const MODE_TYPE_OFFSET: usize = 0x1d753;
const DIFFICULTY_OFFSET: usize = 0x1d756;

pub(super) fn read_current_mission() -> Result<Option<ObservedMission>, MissionRefreshError> {
    let context = game::context();
    let (Some(module_base), Some(read_memory)) = (context.module_base, context.read_memory) else {
        return Ok(None);
    };
    let base = unsafe { module_base(context.host_context as *mut c_void) };
    if base == 0 {
        return Ok(None);
    }

    let Some(root) = read_non_null_pointer(
        &context,
        read_memory,
        checked_address(base, GLOBAL_ROOT_RVA, "global root")?,
    )?
    else {
        return Ok(None);
    };
    let Some(owner) = read_non_null_pointer(
        &context,
        read_memory,
        checked_address(root, GLOBAL_OWNER_OFFSET, "global owner")?,
    )?
    else {
        return Ok(None);
    };
    let Some(game_state) = read_non_null_pointer(
        &context,
        read_memory,
        checked_address(owner, GLOBAL_STATE_OFFSET, "game state")?,
    )?
    else {
        return Ok(None);
    };

    let runtime_id = read_u16(
        &context,
        read_memory,
        checked_address(game_state, MISSION_ID_OFFSET, "mission id")?,
    )?;
    let mode = MissionMode::from_raw(read_u8(
        &context,
        read_memory,
        checked_address(game_state, MODE_TYPE_OFFSET, "mission mode")?,
    )?);
    let Some(mode) = mode else {
        return Ok(None);
    };
    let difficulty = DifficultyId::from_raw(read_u8(
        &context,
        read_memory,
        checked_address(game_state, DIFFICULTY_OFFSET, "difficulty")?,
    )?);

    Ok(Some(ObservedMission {
        runtime_id,
        mode,
        difficulty,
    }))
}

fn checked_address(
    base: usize,
    offset: usize,
    field: &'static str,
) -> Result<usize, MissionRefreshError> {
    base.checked_add(offset)
        .ok_or(MissionRefreshError::AddressOverflow { field })
}

fn read_non_null_pointer(
    context: &game::GameContext,
    read_memory: crate::ffi::HostReadMemoryFn,
    address: usize,
) -> Result<Option<usize>, MissionRefreshError> {
    let bytes = read_bytes::<8>(context, read_memory, address)?;
    let value = u64::from_le_bytes(bytes) as usize;
    Ok((value != 0).then_some(value))
}

fn read_u16(
    context: &game::GameContext,
    read_memory: crate::ffi::HostReadMemoryFn,
    address: usize,
) -> Result<u16, MissionRefreshError> {
    read_bytes::<2>(context, read_memory, address).map(u16::from_le_bytes)
}

fn read_u8(
    context: &game::GameContext,
    read_memory: crate::ffi::HostReadMemoryFn,
    address: usize,
) -> Result<u8, MissionRefreshError> {
    read_bytes::<1>(context, read_memory, address).map(|bytes| bytes[0])
}

fn read_bytes<const N: usize>(
    context: &game::GameContext,
    read_memory: crate::ffi::HostReadMemoryFn,
    address: usize,
) -> Result<[u8; N], MissionRefreshError> {
    let mut bytes = [0; N];
    let code = unsafe {
        read_memory(
            context.host_context as *mut c_void,
            address,
            bytes.as_mut_ptr(),
            bytes.len(),
        )
    };
    if code == 0 {
        Ok(bytes)
    } else {
        Err(MissionRefreshError::ReadFailed { address, code })
    }
}
