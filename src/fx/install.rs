use std::sync::{Mutex, OnceLock};

use crate::{diagnostics, game};

use super::{
    AURA_DURATION_MASK, AURA_DURATION_PATTERN, FxAuraPlan, WEAPON_AURA_ID_MASK,
    WEAPON_AURA_ID_PATTERN,
    arena::{self, CaveArena, InlineHook},
    caves, data, detour, memory,
};

static INSTALL_STATE: OnceLock<Mutex<Option<InstallState>>> = OnceLock::new();

struct InstallState {
    data: data::AuraDataPtrs,
    _arena: CaveArena,
    _aura_update_hook: Option<InlineHook>,
}

pub(super) fn apply_plan(plan: &FxAuraPlan) -> Result<Option<bool>, String> {
    if let Ok(guard) = install_state().lock() {
        if let Some(state) = guard.as_ref() {
            data::publish_plan(state.data, plan);
            publish_active_character(state.data);
            return Ok(Some(true));
        }
    }
    Ok(None)
}

pub(super) fn install_or_update(plan: &FxAuraPlan) -> Result<bool, String> {
    let mut guard = install_state()
        .lock()
        .map_err(|_| "fx install state lock poisoned".to_string())?;
    if let Some(state) = guard.as_ref() {
        data::publish_plan(state.data, plan);
        publish_active_character(state.data);
        return Ok(true);
    }

    let installed = install_now(plan)?;
    data::publish_plan(installed.data, plan);
    publish_active_character(installed.data);
    *guard = Some(installed);
    Ok(true)
}

fn install_now(plan: &FxAuraPlan) -> Result<InstallState, String> {
    if missing_host_memory_api() {
        return Err("host memory api missing".to_string());
    }

    diagnostics::info("fx", "scanning TestWeaponAuraV2 signature");
    let id_site = memory::scan(WEAPON_AURA_ID_PATTERN, WEAPON_AURA_ID_MASK)
        .ok_or_else(|| "weapon aura id signature not found".to_string())?;
    diagnostics::info(
        "fx",
        format!("TestWeaponAuraV2 signature site=0x{id_site:x}"),
    );

    let duration_site = if plan.force_effect_id {
        diagnostics::info("fx", "scanning TestWeaponAuraDuration signature");
        let site = memory::scan(AURA_DURATION_PATTERN, AURA_DURATION_MASK)
            .ok_or_else(|| "aura duration signature not found".to_string())?;
        diagnostics::info(
            "fx",
            format!("TestWeaponAuraDuration signature site=0x{site:x}"),
        );
        Some(site)
    } else {
        None
    };

    let mut arena = CaveArena::new(id_site)?;
    diagnostics::info(
        "fx",
        format!(
            "aura cave arena base=0x{:x} size=0x{:x}",
            arena.base,
            arena::CAVE_ARENA_SIZE
        ),
    );

    let shared_data = data::build_shared_data(&mut arena, plan)?;
    diagnostics::info(
        "fx",
        format!(
            "aura shared data enabled=0x{:x} force_effect_id=0x{:x} effect_id=0x{:x} local_player_filter=0x{:x}",
            shared_data.enabled,
            shared_data.force_effect_id,
            shared_data.effect_id,
            shared_data.local_player_filter
        ),
    );

    let aura_update_hook = if plan.force_effect_id {
        diagnostics::info("fx", "installing aura update detour");
        let (function_entry, hook) =
            detour::install_aura_update_hook(&mut arena, id_site, shared_data)?;
        diagnostics::info(
            "fx",
            format!(
                "aura update hook entry=0x{function_entry:x} trampoline=0x{:x}",
                hook.trampoline
            ),
        );
        Some(hook)
    } else {
        None
    };

    if let Some(duration_site) = duration_site {
        diagnostics::info("fx", "building TestWeaponAuraDuration cave");
        let cave = caves::build_duration_cave(
            &mut arena,
            duration_site + AURA_DURATION_PATTERN.len(),
            shared_data,
        )?;
        diagnostics::info("fx", format!("duration cave entry=0x{:x}", cave.entry));
        unsafe {
            arena::patch_jump(duration_site, cave.entry, AURA_DURATION_PATTERN.len())?;
        }
    }

    diagnostics::info(
        "fx",
        format!(
            "aura hooks installed id_site=0x{id_site:x} duration_site={}",
            duration_site
                .map(|site| format!("0x{site:x}"))
                .unwrap_or_else(|| "skipped".to_string())
        ),
    );
    Ok(InstallState {
        data: shared_data,
        _arena: arena,
        _aura_update_hook: aura_update_hook,
    })
}

fn publish_active_character(data: data::AuraDataPtrs) {
    let Some(active) = game::active_character() else {
        return;
    };
    data::write_usize(data.local_player, active.local_player);
    data::write_usize(data.local_player_fx_owner, active.fx_owner);
}

fn missing_host_memory_api() -> bool {
    let context = game::context();
    context.read_memory.is_none() || context.write_memory.is_none() || context.scan_memory.is_none()
}

fn install_state() -> &'static Mutex<Option<InstallState>> {
    INSTALL_STATE.get_or_init(|| Mutex::new(None))
}

pub(super) fn reset_for_test() {
    if let Ok(mut guard) = install_state().lock() {
        *guard = None;
    }
}
