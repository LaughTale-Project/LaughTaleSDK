//! Configurable FPS cap patch based on `idea/FPS_Unlocker.CT`.

#[cfg(windows)]
use crate::fx::{
    arena::{CaveArena, patch_jump},
    asm::{AbsoluteJumpMode, emit_absolute_jump, emit_mov_eax_rip, patch_disp32_vec},
    memory,
};
use std::sync::{Mutex, OnceLock};

const MIN_FPS: u32 = 1;
const MAX_FPS: u32 = 1000;
#[cfg(windows)]
const FPS_PATTERN: &[u8] = &[0x41, 0x89, 0x44, 0x24, 0x30];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FpsReport {
    pub enabled: bool,
    pub fps: Option<u32>,
    pub patch_count: usize,
}

#[cfg(windows)]
struct Runtime {
    fps: u32,
    fps_value: usize,
    site: usize,
    original: [u8; 5],
    _arena: CaveArena,
}

#[cfg(windows)]
#[derive(Default)]
struct FpsState {
    runtime: Option<Runtime>,
}

#[cfg(not(windows))]
#[derive(Default)]
struct FpsState;

static STATE: OnceLock<Mutex<FpsState>> = OnceLock::new();

/// Sets the FPS target. Calling this again updates the existing patch in place.
pub fn set(fps: u32) -> Result<FpsReport, String> {
    validate(fps)?;

    #[cfg(not(windows))]
    {
        let _ = fps;
        return Err("fps control requires the Windows OPPW4 runtime".to_string());
    }

    #[cfg(windows)]
    {
        let mut guard = state()
            .lock()
            .map_err(|_| "fps state lock poisoned".to_string())?;
        if let Some(runtime) = guard.runtime.as_mut() {
            memory::write(runtime.fps_value, &fps.to_le_bytes())?;
            runtime.fps = fps;
            return Ok(report_for(runtime));
        }

        let runtime = install(fps)?;
        let report = report_for(&runtime);
        guard.runtime = Some(runtime);
        Ok(report)
    }
}

/// Restores the original FPS write.
pub fn disable() -> Result<FpsReport, String> {
    #[cfg(not(windows))]
    {
        return Ok(FpsReport::default());
    }

    #[cfg(windows)]
    {
        let mut guard = state()
            .lock()
            .map_err(|_| "fps state lock poisoned".to_string())?;
        let Some(runtime) = guard.runtime.take() else {
            return Ok(FpsReport::default());
        };
        if let Err(error) = memory::write(runtime.site, &runtime.original) {
            guard.runtime = Some(runtime);
            return Err(error);
        }
        Ok(FpsReport::default())
    }
}

/// Returns the current FPS patch state.
pub fn current() -> FpsReport {
    #[cfg(not(windows))]
    {
        return FpsReport::default();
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

fn validate(fps: u32) -> Result<(), String> {
    if !(MIN_FPS..=MAX_FPS).contains(&fps) {
        return Err(format!("fps must be between {MIN_FPS} and {MAX_FPS}"));
    }
    Ok(())
}

#[cfg(windows)]
fn install(fps: u32) -> Result<Runtime, String> {
    let site = memory::scan_verified("fps", FPS_PATTERN, &[1; 5])?;
    let mut original = [0; 5];
    memory::read(site, &mut original)?;

    let mut arena = CaveArena::new(site)?;
    let fps_value = arena.alloc(&fps.to_le_bytes(), 4)?;
    let mut code = Vec::new();
    let fps_load = emit_mov_eax_rip(&mut code);
    code.extend_from_slice(FPS_PATTERN);
    emit_absolute_jump(
        &mut code,
        site + FPS_PATTERN.len(),
        AbsoluteJumpMode::ClobberRax,
    );
    let cave = arena.alloc(&code, 16)?;
    patch_disp32_vec(&mut code, cave, fps_load, fps_value)?;
    arena.write_at(cave, &code);

    unsafe { patch_jump(site, cave, FPS_PATTERN.len())? };
    Ok(Runtime {
        fps,
        fps_value,
        site,
        original,
        _arena: arena,
    })
}

#[cfg(windows)]
fn report_for(runtime: &Runtime) -> FpsReport {
    FpsReport {
        enabled: true,
        fps: Some(runtime.fps),
        patch_count: 1,
    }
}

fn state() -> &'static Mutex<FpsState> {
    STATE.get_or_init(|| Mutex::new(FpsState::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fps_validation_rejects_zero_and_unreasonable_values() {
        assert!(validate(1).is_ok());
        assert!(validate(240).is_ok());
        assert!(validate(0).is_err());
        assert!(validate(MAX_FPS + 1).is_err());
    }
}
