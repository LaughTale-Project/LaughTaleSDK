//! Runtime effect state driven by TypeScript contracts.

pub(crate) mod arena;
pub(crate) mod asm;
mod caves;
mod color;
mod data;
mod detour;
mod install;
pub(crate) mod memory;

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::thread;
use std::time::Duration;

use crate::diagnostics;

pub use color::{ColorApplyReport, ColorLayoutStatus, RgbaColor};

const WEAPON_AURA_ID_PATTERN: &[u8] = &[0x44, 0x8b, 0x7b, 0x54, 0x41, 0x8b, 0x50, 0x04];
const WEAPON_AURA_ID_MASK: &[u8] = &[1; 8];
const AURA_DURATION_PATTERN: &[u8] = &[0xf3, 0x0f, 0x10, 0x9f, 0xe8, 0x02, 0x00, 0x00];
const AURA_DURATION_MASK: &[u8] = &[1; 8];

static STATE: OnceLock<Mutex<FxState>> = OnceLock::new();
static INSTALL_WORKER_STARTED: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FxTarget {
    All,
    LocalPlayer,
    Character { id: String, runtime_id: u16 },
}

impl FxTarget {
    pub fn label(&self) -> String {
        match self {
            Self::All => "all".to_string(),
            Self::LocalPlayer => "localPlayer".to_string(),
            Self::Character { id, .. } => id.clone(),
        }
    }

    pub fn uses_local_player_filter(&self) -> bool {
        matches!(self, Self::LocalPlayer | Self::Character { .. })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FxAuraPlan {
    pub enabled: bool,
    pub target: FxTarget,
    pub effect_id: u32,
    pub force_effect_id: bool,
    pub animation_speed: f32,
    pub loop_start: f32,
    pub loop_end: f32,
    pub required_character_ids: Vec<u16>,
}

impl Default for FxAuraPlan {
    fn default() -> Self {
        Self {
            enabled: true,
            target: FxTarget::All,
            effect_id: 2830,
            force_effect_id: true,
            animation_speed: 0.6,
            loop_start: 0.1,
            loop_end: 1.9,
            required_character_ids: Vec::new(),
        }
    }
}

#[derive(Default)]
struct FxState {
    plan: Option<FxAuraPlan>,
    active_effects: BTreeMap<String, FxAuraPlan>,
    active_order: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FxApplyReport {
    pub installed: Option<bool>,
}

pub fn set_aura(plan: FxAuraPlan) -> Result<FxApplyReport, String> {
    add_effect("__legacy_aura", plan)
}

pub fn set_rgba_color(effect_id: u32, color: RgbaColor) -> Result<ColorApplyReport, String> {
    let report = color::set_request(effect_id, color)?;
    start_install_worker();
    Ok(report)
}

pub fn clear_rgba_color() -> ColorApplyReport {
    color::clear_request()
}

pub fn add_effect(name: impl Into<String>, plan: FxAuraPlan) -> Result<FxApplyReport, String> {
    let name = normalize_effect_name(name.into())?;
    let installed = install::apply_plan(&plan)?;
    let state = state();
    let mut guard = state
        .lock()
        .map_err(|_| "fx state lock poisoned".to_string())?;
    diagnostics::info(
        "fx",
        format!(
            "effect registered enabled={} target={} effect_id={} force={} speed={} loop_start={} loop_end={} required_ids={}",
            plan.enabled,
            plan.target.label(),
            plan.effect_id,
            plan.force_effect_id,
            plan.animation_speed,
            plan.loop_start,
            plan.loop_end,
            format_required_ids(&plan.required_character_ids)
        ),
    );
    guard.active_effects.insert(name.clone(), plan.clone());
    guard.active_order.retain(|entry| entry != &name);
    guard.active_order.push(name.clone());
    guard.plan = Some(plan);
    start_install_worker();
    Ok(FxApplyReport { installed })
}

pub fn clear_effect(name: &str) -> Result<FxApplyReport, String> {
    let name = normalize_effect_name(name.to_string())?;
    let state = state();
    let mut guard = state
        .lock()
        .map_err(|_| "fx state lock poisoned".to_string())?;
    guard.active_effects.remove(&name);
    guard.active_order.retain(|entry| entry != &name);

    let next_plan = guard
        .active_order
        .last()
        .and_then(|entry| guard.active_effects.get(entry))
        .cloned();
    let plan = match next_plan {
        Some(plan) => plan,
        None => {
            let mut disabled = guard.plan.clone().unwrap_or_default();
            disabled.enabled = false;
            disabled
        }
    };
    drop(guard);

    let installed = install::apply_plan(&plan)?;
    let mut guard = state
        .lock()
        .map_err(|_| "fx state lock poisoned".to_string())?;
    guard.plan = Some(plan);
    Ok(FxApplyReport { installed })
}

pub fn disable_aura() -> Result<FxApplyReport, String> {
    clear_effect("__legacy_aura")
}

pub fn current_plan() -> Option<FxAuraPlan> {
    state().lock().ok().and_then(|guard| guard.plan.clone())
}

pub fn reset_for_test() {
    if let Ok(mut guard) = state().lock() {
        *guard = FxState::default();
    }
    install::reset_for_test();
    color::clear_request();
    INSTALL_WORKER_STARTED.store(false, Ordering::Release);
}

fn state() -> &'static Mutex<FxState> {
    STATE.get_or_init(|| Mutex::new(FxState::default()))
}

fn start_install_worker() {
    if INSTALL_WORKER_STARTED
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        return;
    }

    let _ = thread::Builder::new()
        .name("ltsdk-fx-install".to_string())
        .spawn(|| {
            for attempt in 1..=120 {
                if let Some(plan) = effective_install_plan() {
                    match install::install_or_update(&plan) {
                        Ok(true) => {
                            diagnostics::info("fx", "effect runtime hook installed");
                            maintain_installed_runtime();
                            break;
                        }
                        Ok(false) => {}
                        Err(reason) => {
                            if attempt == 1 || attempt % 20 == 0 {
                                diagnostics::warn(
                                    "fx",
                                    format!(
                                        "effect runtime install deferred attempt={attempt}: {reason}"
                                    ),
                                );
                            }
                        }
                    }
                }
                thread::sleep(Duration::from_millis(250));
            }
            INSTALL_WORKER_STARTED.store(false, Ordering::Release);
        });
}

fn maintain_installed_runtime() {
    for _ in 0..1200 {
        let Some(plan) = effective_install_plan() else {
            thread::sleep(Duration::from_millis(250));
            continue;
        };
        if let Err(reason) = install::install_or_update(&plan) {
            diagnostics::warn("fx", format!("effect runtime refresh failed: {reason}"));
        }
        thread::sleep(Duration::from_millis(250));
    }
}
fn effective_install_plan() -> Option<FxAuraPlan> {
    current_plan().or_else(|| {
        color::request().map(|request| FxAuraPlan {
            target: FxTarget::LocalPlayer,
            effect_id: request.effect_id,
            force_effect_id: false,
            ..FxAuraPlan::default()
        })
    })
}

fn normalize_effect_name(name: String) -> Result<String, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("effect name is empty".to_string());
    }
    Ok(name.to_string())
}

fn format_required_ids(ids: &[u16]) -> String {
    if ids.is_empty() {
        return "any".to_string();
    }
    ids.iter().map(u16::to_string).collect::<Vec<_>>().join(",")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgba_request_alone_builds_a_non_forcing_local_observer_plan() {
        reset_for_test();
        set_rgba_color(2830, RgbaColor::new(0.2, 0.7, 1.0, 1.0).unwrap())
            .expect("arm RGBA request");

        let plan = effective_install_plan().expect("observer plan");

        assert!(plan.enabled);
        assert_eq!(plan.effect_id, 2830);
        assert_eq!(plan.target, FxTarget::LocalPlayer);
        assert!(!plan.force_effect_id);
    }
}
