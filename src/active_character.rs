//! Active local player/character fallback sourced from the old OPPW4 runtime hook.

use std::mem;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};

use crate::diagnostics;
use crate::ffi::Oppw4ActiveCharacter;
use crate::fx::{arena::CaveArena, asm, memory};

const LOCAL_PLAYER_PATTERN: &[u8] = &[0x48, 0x8b, 0x80, 0xd0, 0x02, 0x00, 0x00, 0xf3];
const LOCAL_PLAYER_MASK: &[u8] = &[1; 8];
const LOCAL_PLAYER_ORIGINAL_LEN: usize = 7;

static INSTALL_STARTED: AtomicBool = AtomicBool::new(false);
static RAW_LOCAL_PLAYER: AtomicUsize = AtomicUsize::new(0);
static RUNTIME_ID: AtomicU16 = AtomicU16::new(u16::MAX);
static ALT_ID: AtomicU16 = AtomicU16::new(u16::MAX);
static LOCAL_PLAYER: AtomicUsize = AtomicUsize::new(0);
static FX_OWNER: AtomicUsize = AtomicUsize::new(0);
static SOURCE: AtomicUsize = AtomicUsize::new(0);
static SEQUENCE: AtomicU64 = AtomicU64::new(0);
static ARENA: OnceLock<Mutex<Option<CaveArena>>> = OnceLock::new();

pub fn start() {
    if INSTALL_STARTED
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return;
    }

    if let Err(error) = install_local_player_hook() {
        diagnostics::warn(
            "active_character",
            format!("local player hook failed: {error}"),
        );
        INSTALL_STARTED.store(false, Ordering::SeqCst);
    }
}

pub fn snapshot() -> Option<Oppw4ActiveCharacter> {
    publish_raw_local_player();
    let runtime_id = RUNTIME_ID.load(Ordering::Acquire);
    let local_player = LOCAL_PLAYER.load(Ordering::Relaxed);
    if runtime_id == u16::MAX || local_player == 0 {
        return None;
    }
    Some(Oppw4ActiveCharacter {
        runtime_id,
        alt_id: ALT_ID.load(Ordering::Relaxed),
        flags: 0,
        local_player,
        fx_owner: FX_OWNER.load(Ordering::Relaxed),
        source: SOURCE.load(Ordering::Relaxed),
        sequence: SEQUENCE.load(Ordering::Relaxed),
    })
}

pub fn reset_for_test() {
    INSTALL_STARTED.store(false, Ordering::SeqCst);
    RAW_LOCAL_PLAYER.store(0, Ordering::Relaxed);
    RUNTIME_ID.store(u16::MAX, Ordering::Relaxed);
    ALT_ID.store(u16::MAX, Ordering::Relaxed);
    LOCAL_PLAYER.store(0, Ordering::Relaxed);
    FX_OWNER.store(0, Ordering::Relaxed);
    SOURCE.store(0, Ordering::Relaxed);
    SEQUENCE.store(0, Ordering::Relaxed);
    if let Ok(mut arena) = ARENA.get_or_init(|| Mutex::new(None)).lock() {
        *arena = None;
    }
}

fn install_local_player_hook() -> Result<(), String> {
    let address = memory::scan(LOCAL_PLAYER_PATTERN, LOCAL_PLAYER_MASK)
        .ok_or_else(|| "local player signature not found".to_string())?;
    diagnostics::info(
        "active_character",
        format!("local player signature site=0x{address:x}"),
    );

    let original = &LOCAL_PLAYER_PATTERN[..LOCAL_PLAYER_ORIGINAL_LEN];
    let mut current = vec![0u8; original.len()];
    memory::read(address, &mut current)?;
    if current != original {
        return Err(format!(
            "unexpected local player bytes address=0x{address:x} expected={} got={}",
            hex(original),
            hex(&current)
        ));
    }

    let mut arena = CaveArena::new(address)?;
    let cave = build_local_player_cave(address + original.len(), original);
    let cave_address = arena.alloc(&cave, 16)?;
    let mut patch = vec![0x90; original.len()];
    asm::write_rel32_jump(&mut patch, address, 5, cave_address)?;
    memory::write(address, &patch)?;

    let mut guard = ARENA
        .get_or_init(|| Mutex::new(None))
        .lock()
        .map_err(|_| "active character arena lock poisoned".to_string())?;
    *guard = Some(arena);
    diagnostics::info(
        "active_character",
        format!("local player hook installed cave=0x{cave_address:x}"),
    );
    Ok(())
}

fn build_local_player_cave(return_address: usize, original: &[u8]) -> Vec<u8> {
    let mut code = Vec::new();
    code.extend_from_slice(original);
    code.push(0x51);
    code.extend_from_slice(&[0x48, 0xb9]);
    code.extend_from_slice(&raw_local_player_address().to_le_bytes());
    code.extend_from_slice(&[0x48, 0x89, 0x01]);
    code.push(0x59);
    asm::emit_absolute_jump(&mut code, return_address, asm::AbsoluteJumpMode::ClobberRax);
    code
}

fn raw_local_player_address() -> u64 {
    (&RAW_LOCAL_PLAYER as *const AtomicUsize as usize) as u64
}

fn publish_raw_local_player() {
    let local_player = RAW_LOCAL_PLAYER.load(Ordering::Acquire);
    if local_player == 0 || local_player == LOCAL_PLAYER.load(Ordering::Relaxed) {
        return;
    }

    let fx_owner = local_player.checked_add(0x460).unwrap_or(0);
    let source = read_usize(local_player + 0x118).unwrap_or(0);
    let runtime_id = read_u16(source + 0x2).unwrap_or(u16::MAX);
    let alt_id = read_u16(source).unwrap_or(u16::MAX);

    LOCAL_PLAYER.store(local_player, Ordering::Relaxed);
    FX_OWNER.store(fx_owner, Ordering::Relaxed);
    SOURCE.store(source, Ordering::Relaxed);
    ALT_ID.store(alt_id, Ordering::Relaxed);
    RUNTIME_ID.store(runtime_id, Ordering::Release);
    SEQUENCE.fetch_add(1, Ordering::AcqRel);
    diagnostics::info(
        "active_character",
        format!(
            "local player published runtime_id={} alt_id={} local_player=0x{:x} fx_owner=0x{:x} source=0x{:x}",
            runtime_id, alt_id, local_player, fx_owner, source
        ),
    );
}

fn read_u16(address: usize) -> Option<u16> {
    read_value(address)
}

fn read_usize(address: usize) -> Option<usize> {
    read_value(address)
}

fn read_value<T: Copy>(address: usize) -> Option<T> {
    if address == 0 {
        return None;
    }
    let mut value = mem::MaybeUninit::<T>::uninit();
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(value.as_mut_ptr().cast::<u8>(), mem::size_of::<T>())
    };
    memory::read(address, bytes)
        .ok()
        .map(|()| unsafe { value.assume_init() })
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_player_cave_preserves_original_instruction_first() {
        let original = &LOCAL_PLAYER_PATTERN[..LOCAL_PLAYER_ORIGINAL_LEN];
        let code = build_local_player_cave(0x1234, original);

        assert!(code.starts_with(original));
        assert!(code.windows(3).any(|window| window == [0x48, 0x89, 0x01]));
    }

    #[test]
    fn local_player_cave_does_not_call_back_into_rust() {
        let original = &LOCAL_PLAYER_PATTERN[..LOCAL_PLAYER_ORIGINAL_LEN];
        let code = build_local_player_cave(0x1234, original);

        assert!(!code.windows(2).any(|window| window == [0xff, 0xd0]));
        assert!(code.windows(2).any(|window| window == [0x51, 0x48]));
        assert!(code.windows(2).any(|window| window == [0x01, 0x59]));
    }
}
