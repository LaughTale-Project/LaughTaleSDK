//! Dialogue timer controls backed by the signatures from the legacy CT table.

#[cfg(windows)]
use crate::diagnostics;
#[cfg(windows)]
use crate::fx::memory;
#[cfg(windows)]
use crate::fx::{
    arena::{CaveArena, patch_jump},
    asm::{AbsoluteJumpMode, emit_absolute_jump, emit_mulss_xmm1_rip, patch_disp32_vec},
};
use std::sync::{Mutex, OnceLock};

const INSTANT_SPEED: f32 = 0.0;
const MAX_SPEED: f32 = 100.0;

#[cfg(windows)]
const CONVERSATION_SPEED_PATTERN: &[u8] = &[
    0xf3, 0x0f, 0x10, 0x80, 0x70, 0x02, 0x00, 0x00, 0xf3, 0x0f, 0x5c, 0xc1, 0xf3, 0x0f, 0x11, 0x80,
    0x70, 0x02, 0x00, 0x00,
];
#[cfg(windows)]
const SYSTEM_SPEED_PATTERN: &[u8] = &[
    0xf3, 0x41, 0x0f, 0x11, 0x8d, 0x70, 0x02, 0x00, 0x00, 0x48, 0x8b, 0x56, 0x50,
];

const CONVERSATION_INSTANT_PATTERN: &[u8] = &[
    0x89, 0x8e, 0x70, 0x02, 0x00, 0x00, 0x48, 0x8b, 0x05, 0, 0, 0, 0, 0x48, 0x8b, 0x48, 0x18, 0x48,
    0x8b, 0x41, 0x60, 0x8b, 0x88, 0, 0, 0, 0, 0x89, 0x8e, 0x74, 0x02, 0x00, 0x00,
];
const CONVERSATION_INSTANT_MASK: &[u8] = &[
    1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 0, 0, 0, 1, 1, 1, 1, 1,
    1,
];
#[cfg(windows)]
const SYSTEM_TIMER_PATTERN: &[u8] = &[0xf3, 0x41, 0x0f, 0x11, 0x8d, 0x70, 0x02, 0x00, 0x00];
#[cfg(windows)]
const SYSTEM_SKIP_PATTERN: &[u8] = &[0x41, 0x89, 0x85, 0x74, 0x02, 0x00, 0x00];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DialogueReport {
    pub enabled: bool,
    pub speed: Option<f32>,
    pub patch_count: usize,
}

#[cfg(windows)]
struct AppliedPatch {
    site: usize,
    original: Vec<u8>,
}

#[cfg(windows)]
struct ScaledRuntime {
    speed: f32,
    speed_value: usize,
    patches: Vec<AppliedPatch>,
    _arena: CaveArena,
}

#[cfg(windows)]
struct InstantRuntime {
    patches: Vec<AppliedPatch>,
}

#[cfg(windows)]
enum Runtime {
    Scaled(ScaledRuntime),
    Instant(InstantRuntime),
}

#[cfg(windows)]
#[derive(Default)]
struct DialogueState {
    runtime: Option<Runtime>,
}

#[cfg(not(windows))]
#[derive(Default)]
struct DialogueState;

static STATE: OnceLock<Mutex<DialogueState>> = OnceLock::new();

/// Sets the dialogue timer multiplier. `0` keeps the legacy instant-dialogue behavior.
pub fn set_speed(speed: f32) -> Result<DialogueReport, String> {
    validate_speed(speed)?;

    #[cfg(not(windows))]
    {
        let _ = speed;
        return Err("dialogue speed requires the Windows OPPW4 runtime".to_string());
    }

    #[cfg(windows)]
    {
        let state = state();
        let mut guard = state
            .lock()
            .map_err(|_| "dialogue state lock poisoned".to_string())?;

        if let Some(runtime) = guard.runtime.as_mut() {
            match runtime {
                Runtime::Scaled(runtime) if speed > INSTANT_SPEED => {
                    memory::write(runtime.speed_value, &speed.to_bits().to_le_bytes())?;
                    runtime.speed = speed;
                    return Ok(report_for(runtime));
                }
                Runtime::Instant(_) if speed == INSTANT_SPEED => {
                    return Ok(DialogueReport {
                        enabled: true,
                        speed: Some(INSTANT_SPEED),
                        patch_count: 4,
                    });
                }
                _ => restore_runtime(runtime)?,
            }
            guard.runtime = None;
        }

        let runtime = if speed == INSTANT_SPEED {
            Runtime::Instant(install_instant()?)
        } else {
            Runtime::Scaled(install_scaled(speed)?)
        };
        let report = report_for_runtime(&runtime);
        guard.runtime = Some(runtime);
        diagnostics::info(
            "dialogue",
            format!(
                "dialogue speed enabled speed={} patches={}",
                speed, report.patch_count
            ),
        );
        Ok(report)
    }
}

/// Restores the original dialogue instructions.
pub fn disable() -> Result<DialogueReport, String> {
    #[cfg(not(windows))]
    {
        return Ok(DialogueReport::default());
    }

    #[cfg(windows)]
    {
        let state = state();
        let mut guard = state
            .lock()
            .map_err(|_| "dialogue state lock poisoned".to_string())?;
        let Some(runtime) = guard.runtime.as_ref() else {
            return Ok(DialogueReport::default());
        };
        restore_runtime(runtime)?;
        guard.runtime = None;
        diagnostics::info("dialogue", "dialogue speed disabled");
        Ok(DialogueReport::default())
    }
}

/// Returns the current dialogue speed state.
pub fn current() -> DialogueReport {
    #[cfg(not(windows))]
    {
        return DialogueReport::default();
    }

    #[cfg(windows)]
    {
        state()
            .lock()
            .ok()
            .and_then(|guard| guard.runtime.as_ref().map(report_for_runtime))
            .unwrap_or_default()
    }
}

fn validate_speed(speed: f32) -> Result<(), String> {
    if !speed.is_finite() || !(0.0..=MAX_SPEED).contains(&speed) {
        return Err(format!("dialogue speed must be between 0 and {MAX_SPEED}"));
    }
    Ok(())
}

#[cfg(windows)]
fn install_scaled(speed: f32) -> Result<ScaledRuntime, String> {
    let conversation =
        memory::scan_verified("conversation speed", CONVERSATION_SPEED_PATTERN, &[1; 20])?;
    let system = memory::scan_verified("system dialogue speed", SYSTEM_SPEED_PATTERN, &[1; 13])?;

    let mut arena = crate::fx::arena::CaveArena::new(conversation)?;
    let speed_value = arena.alloc(&speed.to_bits().to_le_bytes(), 4)?;
    let conversation_cave = make_conversation_cave(&mut arena, conversation, speed_value)?;
    let system_cave = make_system_cave(&mut arena, system, speed_value)?;
    let patches = vec![
        AppliedPatch {
            site: conversation,
            original: read_original(conversation, CONVERSATION_SPEED_PATTERN.len())?,
        },
        AppliedPatch {
            site: system,
            original: read_original(system, SYSTEM_SPEED_PATTERN.len())?,
        },
    ];
    apply_jumps(&patches, &[conversation_cave, system_cave])?;
    Ok(ScaledRuntime {
        speed,
        speed_value,
        patches,
        _arena: arena,
    })
}

#[cfg(windows)]
fn make_conversation_cave(
    arena: &mut crate::fx::arena::CaveArena,
    site: usize,
    speed_value: usize,
) -> Result<usize, String> {
    let mut code = CONVERSATION_SPEED_PATTERN[..8].to_vec();
    let speed_load = crate::fx::asm::emit_mulss_xmm1_rip(&mut code);
    code.extend_from_slice(&[
        0xf3, 0x0f, 0x5c, 0xc1, 0xf3, 0x0f, 0x11, 0x80, 0x70, 0x02, 0x00, 0x00,
    ]);
    crate::fx::asm::emit_absolute_jump(
        &mut code,
        site + CONVERSATION_SPEED_PATTERN.len(),
        crate::fx::asm::AbsoluteJumpMode::ClobberRax,
    );
    let cave = arena.alloc(&code, 16)?;
    crate::fx::asm::patch_disp32_vec(&mut code, cave, speed_load, speed_value)?;
    arena.write_at(cave, &code);
    Ok(cave)
}

#[cfg(windows)]
fn make_system_cave(
    arena: &mut crate::fx::arena::CaveArena,
    site: usize,
    speed_value: usize,
) -> Result<usize, String> {
    let mut code = Vec::new();
    let speed_load = crate::fx::asm::emit_mulss_xmm1_rip(&mut code);
    code.extend_from_slice(&[
        0xf3, 0x41, 0x0f, 0x11, 0x8d, 0x70, 0x02, 0x00, 0x00, 0x48, 0x8b, 0x56, 0x50,
    ]);
    crate::fx::asm::emit_absolute_jump(
        &mut code,
        site + SYSTEM_SPEED_PATTERN.len(),
        crate::fx::asm::AbsoluteJumpMode::ClobberRax,
    );
    let cave = arena.alloc(&code, 16)?;
    crate::fx::asm::patch_disp32_vec(&mut code, cave, speed_load, speed_value)?;
    arena.write_at(cave, &code);
    Ok(cave)
}

#[cfg(windows)]
fn install_instant() -> Result<InstantRuntime, String> {
    let conversation = memory::scan_verified(
        "instant conversation",
        CONVERSATION_INSTANT_PATTERN,
        CONVERSATION_INSTANT_MASK,
    )?;
    let timer = memory::scan_verified("instant system timer", SYSTEM_TIMER_PATTERN, &[1; 9])?;
    let skip = memory::scan_verified("instant system skip", SYSTEM_SKIP_PATTERN, &[1; 7])?;
    let patches = vec![
        AppliedPatch {
            site: conversation,
            original: read_original(conversation, 6)?,
        },
        AppliedPatch {
            site: conversation + 27,
            original: read_original(conversation + 27, 6)?,
        },
        AppliedPatch {
            site: timer,
            original: read_original(timer, 9)?,
        },
        AppliedPatch {
            site: skip,
            original: read_original(skip, 7)?,
        },
    ];
    let replacements = patches.iter().map(|patch| vec![0x90; patch.original.len()]);
    apply_replacements(&patches, replacements)?;
    Ok(InstantRuntime { patches })
}

#[cfg(windows)]
fn read_original(site: usize, len: usize) -> Result<Vec<u8>, String> {
    let mut original = vec![0; len];
    memory::read(site, &mut original)?;
    Ok(original)
}

#[cfg(windows)]
fn apply_jumps(patches: &[AppliedPatch], caves: &[usize]) -> Result<(), String> {
    for (patch, cave) in patches.iter().zip(caves) {
        if let Err(error) =
            unsafe { crate::fx::arena::patch_jump(patch.site, *cave, patch.original.len()) }
        {
            restore_patches(patches)?;
            return Err(error);
        }
    }
    Ok(())
}

#[cfg(windows)]
fn apply_replacements(
    patches: &[AppliedPatch],
    replacements: impl IntoIterator<Item = Vec<u8>>,
) -> Result<(), String> {
    let mut applied = 0;
    for (patch, replacement) in patches.iter().zip(replacements) {
        if let Err(error) = memory::write(patch.site, &replacement) {
            restore_patches(&patches[..applied])?;
            return Err(error);
        }
        applied += 1;
    }
    Ok(())
}

#[cfg(windows)]
fn restore_runtime(runtime: &Runtime) -> Result<(), String> {
    match runtime {
        Runtime::Scaled(runtime) => restore_patches(&runtime.patches),
        Runtime::Instant(runtime) => restore_patches(&runtime.patches),
    }
}

#[cfg(windows)]
fn restore_patches(patches: &[AppliedPatch]) -> Result<(), String> {
    for patch in patches {
        memory::write(patch.site, &patch.original)?;
    }
    Ok(())
}

#[cfg(windows)]
fn report_for(runtime: &ScaledRuntime) -> DialogueReport {
    DialogueReport {
        enabled: true,
        speed: Some(runtime.speed),
        patch_count: runtime.patches.len(),
    }
}

#[cfg(windows)]
fn report_for_runtime(runtime: &Runtime) -> DialogueReport {
    match runtime {
        Runtime::Scaled(runtime) => report_for(runtime),
        Runtime::Instant(runtime) => DialogueReport {
            enabled: true,
            speed: Some(INSTANT_SPEED),
            patch_count: runtime.patches.len(),
        },
    }
}

fn state() -> &'static Mutex<DialogueState> {
    STATE.get_or_init(|| Mutex::new(DialogueState::default()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speed_validation_accepts_instant_and_rejects_invalid_values() {
        assert!(validate_speed(0.0).is_ok());
        assert!(validate_speed(2.0).is_ok());
        assert!(validate_speed(-1.0).is_err());
        assert!(validate_speed(f32::NAN).is_err());
        assert!(validate_speed(MAX_SPEED + 1.0).is_err());
    }

    #[test]
    fn instant_conversation_signature_contains_both_writes() {
        assert_eq!(
            &CONVERSATION_INSTANT_PATTERN[..6],
            &[0x89, 0x8e, 0x70, 0x02, 0, 0]
        );
        assert_eq!(
            &CONVERSATION_INSTANT_PATTERN[27..33],
            &[0x89, 0x8e, 0x74, 0x02, 0, 0]
        );
        assert_eq!(
            CONVERSATION_INSTANT_PATTERN.len(),
            CONVERSATION_INSTANT_MASK.len()
        );
    }
}
