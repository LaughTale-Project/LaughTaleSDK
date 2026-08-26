//! Generic Koby-mode character override based on the Koby changer CT entry.

use std::sync::atomic::{AtomicU32, Ordering};

#[cfg(windows)]
use std::sync::{Mutex, OnceLock};

#[cfg(windows)]
use crate::diagnostics;
#[cfg(windows)]
use crate::fx::{
    arena::CaveArena,
    asm::{self, AbsoluteJumpMode},
    memory,
};

#[cfg(windows)]
const UNKNOWN_FLOOR: u32 = u32::MAX;
#[cfg(windows)]
const MAX_FLOOR: u32 = 45;

#[cfg(windows)]
const CHARACTER_PATTERN: &[u8] = &[0x44, 0x0f, 0xb7, 0x8c, 0x02, 0x36, 0xc4, 0x00, 0x00];
#[cfg(windows)]
const FLOOR_PATTERN: &[u8] = &[0x8b, 0x89, 0x60, 0xff, 0x00, 0x00];

static DESIRED_CHARACTER: AtomicU32 = AtomicU32::new(0);
#[cfg(windows)]
static CURRENT_FLOOR: AtomicU32 = AtomicU32::new(UNKNOWN_FLOOR);
#[cfg(windows)]
static STATE: OnceLock<Mutex<State>> = OnceLock::new();

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KobyReport {
    pub enabled: bool,
    pub character_id: Option<u32>,
    pub floor: Option<u32>,
    pub patch_count: usize,
}

#[cfg(windows)]
struct Runtime {
    _arena: CaveArena,
}

#[cfg(windows)]
#[derive(Default)]
struct State {
    runtime: Option<Runtime>,
}

/// Sets the character ID used by the next Koby-mode character setup.
///
/// The API intentionally knows nothing about randomization. A TypeScript mod can choose the
/// value it wants and call this function again when it detects a new floor.
pub fn set_character(character_id: u32) -> Result<KobyReport, String> {
    validate_character_id(character_id)?;

    DESIRED_CHARACTER.store(character_id, Ordering::Release);

    #[cfg(not(windows))]
    {
        return Err("koby character control requires the Windows OPPW4 runtime".to_string());
    }

    #[cfg(windows)]
    {
        let mut guard = state()
            .lock()
            .map_err(|_| "koby state lock poisoned".to_string())?;
        if guard.runtime.is_none() {
            guard.runtime = Some(install()?);
        }
        Ok(report_for(
            guard.runtime.as_ref().expect("runtime installed"),
        ))
    }
}

fn validate_character_id(character_id: u32) -> Result<(), String> {
    if character_id > u16::MAX as u32 {
        return Err(format!("koby character id must fit in u16: {character_id}"));
    }
    Ok(())
}

/// Returns the current generic Koby-mode override state.
pub fn current() -> KobyReport {
    #[cfg(not(windows))]
    {
        KobyReport::default()
    }

    #[cfg(windows)]
    {
        state()
            .lock()
            .ok()
            .and_then(|guard| guard.runtime.as_ref().map(report_for))
            .unwrap_or_default()
    }
}

#[cfg(windows)]
fn state() -> &'static Mutex<State> {
    STATE.get_or_init(|| Mutex::new(State::default()))
}

#[cfg(windows)]
fn install() -> Result<Runtime, String> {
    let character_site = memory::scan_verified("koby character", CHARACTER_PATTERN, &[1; 9])?;
    let floor_site = memory::scan_verified("koby floor", FLOOR_PATTERN, &[1; 6])?;
    let mut arena = CaveArena::new(character_site)?;

    let character_cave = build_character_cave(&mut arena, character_site)?;
    let floor_cave = build_floor_cave(&mut arena, floor_site)?;
    patch_site(character_site, character_cave, CHARACTER_PATTERN.len())?;
    patch_site(floor_site, floor_cave, FLOOR_PATTERN.len())?;

    diagnostics::info(
        "koby",
        format!(
            "generic character override installed character_site=0x{character_site:x} floor_site=0x{floor_site:x}"
        ),
    );

    Ok(Runtime { _arena: arena })
}

#[cfg(windows)]
fn build_character_cave(arena: &mut CaveArena, site: usize) -> Result<usize, String> {
    let mut code = CHARACTER_PATTERN.to_vec();
    let character_load = asm::emit_mov_r9d_rip(&mut code);
    asm::emit_absolute_jump(
        &mut code,
        site + CHARACTER_PATTERN.len(),
        AbsoluteJumpMode::PreserveRax,
    );
    let cave = arena.alloc(&code, 16)?;
    asm::patch_disp32_vec(&mut code, cave, character_load, character_value_address())?;
    arena.write_at(cave, &code);
    Ok(cave)
}

#[cfg(windows)]
fn build_floor_cave(arena: &mut CaveArena, site: usize) -> Result<usize, String> {
    let mut code = FLOOR_PATTERN.to_vec();
    let floor_store = asm::emit_mov_rip_ecx(&mut code);
    asm::emit_absolute_jump(
        &mut code,
        site + FLOOR_PATTERN.len(),
        AbsoluteJumpMode::PreserveRax,
    );
    let cave = arena.alloc(&code, 16)?;
    asm::patch_disp32_vec(&mut code, cave, floor_store, floor_value_address())?;
    arena.write_at(cave, &code);
    Ok(cave)
}

#[cfg(windows)]
fn patch_site(site: usize, cave: usize, overwrite_len: usize) -> Result<(), String> {
    let mut patch = vec![0x90; overwrite_len];
    asm::write_rel32_jump(&mut patch, site, 5, cave)?;
    memory::write(site, &patch)
}

#[cfg(windows)]
fn report_for(_runtime: &Runtime) -> KobyReport {
    let floor = match CURRENT_FLOOR.load(Ordering::Acquire) {
        UNKNOWN_FLOOR => None,
        floor if floor > MAX_FLOOR => None,
        floor => Some(floor),
    };
    KobyReport {
        enabled: true,
        character_id: Some(DESIRED_CHARACTER.load(Ordering::Acquire)),
        floor,
        patch_count: 2,
    }
}

#[cfg(windows)]
fn character_value_address() -> usize {
    (&DESIRED_CHARACTER as *const AtomicU32).cast::<u32>() as usize
}

#[cfg(windows)]
fn floor_value_address() -> usize {
    (&CURRENT_FLOOR as *const AtomicU32).cast::<u32>() as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn character_ids_are_limited_to_the_game_field_width() {
        assert!(validate_character_id(u16::MAX as u32).is_ok());
        assert!(validate_character_id(u16::MAX as u32 + 1).is_err());
    }
}
