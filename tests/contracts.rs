use ltsdk::contracts::{
    CharacterFind, CharacterList, CostumeList, CostumeReplace, DifficultyChangedPayload, FxAdd,
    FxClear, FxClearRgbaColor, FxDisableAura, FxSetAura, FxSetRgbaColor, MovesetReplace,
    PayloadRead, PlayerCharacterChanged, PlayerCurrent, RankCounterCreate, RankCounterCurrent,
    RankCounterUseRequirements, RankResultPayload, RdbReplace, RewardsGrantedPayload,
};
use ltsdk::ffi::Oppw4ActiveCharacter;
use ltsdk::fx;
use ltsdk::game::{self, GameContext};
use ltsdk::nightly::NightlyFeatures;
use ltsdk::rdb;
use ltsdk::runtime::{LtsdkRuntime, LtsdkRuntimeOptions};
use rustts::HostFunction;
use serde_json::json;
use std::sync::{Mutex, MutexGuard, OnceLock};
use tempfile::tempdir;

static TEST_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

fn test_lock() -> MutexGuard<'static, ()> {
    TEST_LOCK
        .get_or_init(|| Mutex::new(()))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

fn reset_rdb_for_test(root: &std::path::Path) {
    rdb::initialize(root.join("game"));
}

#[test]
fn generated_sdk_exposes_ltsdk_contracts() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let generated = temp.path().join("generated");

    runtime
        .write_sdk_files(&generated)
        .expect("write SDK files");
    let sdk = std::fs::read_to_string(generated.join("rustts.sdk.ts")).expect("read SDK");
    let dts = std::fs::read_to_string(generated.join("rustts.d.ts")).expect("read dts");

    assert!(sdk.contains("type CharacterFindInput = string | { id: string; };"));
    assert!(sdk.contains("type CostumeListOutput = { characterId: string; costumes: CostumeInfo[]; reason?: string | null; };"));
    assert!(sdk.contains("type CostumeReplaceOutput = { accepted: boolean; characterId: string; slot: string; replacements: RdbReplaceOutput[]; reason?: string | null; };"));
    assert!(sdk.contains("type RdbReplaceOutput = { accepted: boolean; target: string; payload: string; targetHash?: string | null; payloadSize?: number | null; patchCount?: number | null; reason?: string | null; };"));
    assert!(sdk.contains("export const character = {"));
    assert!(sdk.contains("find(input: CharacterFindInput): CharacterFindOutput"));
    assert!(sdk.contains("list(input: CharacterListInput): CharacterListOutput"));
    assert!(sdk.contains("export const moveset = {"));
    assert!(sdk.contains("replace(input: MovesetReplaceInput): MovesetReplaceOutput"));
    assert!(sdk.contains("type NativeBytes = Uint8Array;"));
    assert!(sdk.contains("type PayloadInfo = { payload: string; bytes: NativeBytes; };"));
    assert!(sdk.contains("export const payload = {"));
    assert!(sdk.contains("read(input: PayloadReadInput): PayloadInfo"));
    assert!(sdk.contains("export const rdb = {"));
    assert!(sdk.contains("replace(input: RdbReplaceInput): RdbReplaceOutput"));
    assert!(sdk.contains("export const costume = {"));
    assert!(sdk.contains("list(input: CostumeListInput): CostumeListOutput"));
    assert!(sdk.contains("replace(input: CostumeReplaceInput): CostumeReplaceOutput"));
    assert!(sdk.contains("export const player = {"));
    assert!(sdk.contains("current(input: PlayerCurrentInput): PlayerCurrentOutput"));
    assert!(sdk.contains(
        "onCharacterChanged(handler: HostEventHandler<\"player.characterChanged\">): void"
    ));
    assert!(sdk.contains("return __ctx.on(\"player.characterChanged\", handler);"));
    assert!(sdk.contains("type FxEffectInput = { effectId: number; force?: boolean | null;"));
    assert!(sdk.contains("type FxAddInput = [string, FxEffectInput];"));
    assert!(sdk.contains("type FxClearOutput = { accepted: boolean; name: string; installed?: boolean | null; reason?: string | null; };"));
    assert!(sdk.contains("type FxSetAuraInput = { effectId: number; target?: string | null;"));
    assert!(sdk.contains("export const fx = {"));
    assert!(sdk.contains("add(name: string, config: FxEffectInput): FxAddOutput"));
    assert!(sdk.contains("clear(input: string): FxClearOutput"));
    assert!(sdk.contains("setAura(input: FxSetAuraInput): FxSetAuraOutput"));
    assert!(sdk.contains("setRGBAColor(input: FxSetRgbaColorInput): FxSetRgbaColorOutput"));
    assert!(sdk.contains("clearRGBAColor(input: FxClearRgbaColorInput): FxClearRgbaColorOutput"));
    assert!(sdk.contains("disableAura(input: FxDisableAuraInput): FxDisableAuraOutput"));
    assert!(sdk.contains("export const game = {"));
    assert!(sdk.contains("onTick(handler: HostEventHandler<\"game.tick\">): void"));
    assert!(sdk.contains("return __ctx.on(\"game.tick\", handler);"));
    assert!(sdk.contains("export const mission = {"));
    assert!(sdk.contains("current(input: MissionCurrentInput): MissionCurrentOutput"));
    assert!(sdk.contains("onStart(handler: HostEventHandler<\"mission.start\">): void"));
    assert!(sdk.contains("onEnd(handler: HostEventHandler<\"mission.end\">): void"));
    assert!(sdk.contains("export const difficulty = {"));
    assert!(sdk.contains("current(input: DifficultyCurrentInput): DifficultyCurrentOutput"));
    assert!(sdk.contains("onChanged(handler: HostEventHandler<\"difficulty.changed\">): void"));
    assert!(sdk.contains("export const rank = {"));
    assert!(sdk.contains("type RankCounterKind = \"count\" | \"time\";"));
    assert!(sdk.contains("type RankCounterSource = \"vanilla\";"));
    assert!(sdk.contains("createCounter(input: RankCounterCreateInput): RankCounterHandle"));
    assert!(sdk.contains(
        "useRequirements(input: RankCounterRequirementsInput): RankCounterMutationOutput"
    ));
    assert!(
        sdk.contains("useRequirements(requirements: RankRequirements): RankCounterMutationOutput")
    );
    assert!(sdk.contains("onResult(handler: HostEventHandler<\"rank.result\">): void"));
    assert!(sdk.contains("export const rewards = {"));
    assert!(sdk.contains("onGranted(handler: HostEventHandler<\"rewards.granted\">): void"));
    assert!(sdk.contains("export const overlay = {"));
    assert!(sdk.contains("numberValue?: number | null"));
    assert!(sdk.contains("checked?: boolean | null"));
    assert!(sdk.contains("registerTab(tab: OverlayTab): OverlayMutationOutput"));
    assert!(sdk.contains("unregisterTab(tabId: string): OverlayMutationOutput"));
    assert!(sdk.contains("onAction(handler: HostEventHandler<\"overlay.action\">): void"));
    assert!(dts.contains("declare namespace costume"));
    assert!(dts.contains("export function list(input: CostumeListInput): CostumeListOutput"));
    assert!(
        dts.contains("export function replace(input: CostumeReplaceInput): CostumeReplaceOutput")
    );
    assert!(dts.contains("declare namespace fx"));
    assert!(dts.contains("export function add(name: string, config: FxEffectInput): FxAddOutput"));
    assert!(dts.contains("export function clear(input: string): FxClearOutput"));
    assert!(dts.contains("export function setAura(input: FxSetAuraInput): FxSetAuraOutput"));
    assert!(dts.contains(
        "export function setRGBAColor(input: FxSetRgbaColorInput): FxSetRgbaColorOutput"
    ));
    assert!(dts.contains(
        "export function clearRGBAColor(input: FxClearRgbaColorInput): FxClearRgbaColorOutput"
    ));
    assert!(
        dts.contains("export function disableAura(input: FxDisableAuraInput): FxDisableAuraOutput")
    );
    assert!(dts.contains("declare namespace rdb"));
    assert!(dts.contains("export function replace(input: RdbReplaceInput): RdbReplaceOutput"));
    assert!(dts.contains("declare namespace payload"));
    assert!(dts.contains("export function read(input: PayloadReadInput): PayloadInfo"));
    assert!(dts.contains("\"player.characterChanged\": PlayerCharacterChangedPayload"));
    assert!(dts.contains("\"game.tick\": GameTickPayload"));
    assert!(dts.contains("\"mission.start\": MissionStartPayload"));
    assert!(dts.contains("\"mission.end\": MissionEndPayload"));
    assert!(dts.contains("\"difficulty.changed\": DifficultyChangedPayload"));
    assert!(dts.contains("\"rank.result\": RankResultPayload"));
    assert!(dts.contains("\"rewards.granted\": RewardsGrantedPayload"));
    assert!(dts.contains("\"overlay.action\": OverlayAction"));
    assert!(dts.contains("export function registerTab(tab: OverlayTab): OverlayMutationOutput"));
    assert!(dts.contains("export function unregisterTab(tabId: string): OverlayMutationOutput"));

    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn disabled_nightly_contracts_are_absent_from_generated_sdk() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let runtime = LtsdkRuntime::new(
        LtsdkRuntimeOptions::new(temp.path().join("cache"))
            .with_nightly_features(NightlyFeatures::all_disabled()),
    )
    .expect("create runtime");
    let generated = temp.path().join("generated");

    runtime
        .write_sdk_files(&generated)
        .expect("write SDK files");
    let declarations =
        std::fs::read_to_string(generated.join("rustts.d.ts")).expect("read declarations");

    assert!(declarations.contains("namespace character"));
    assert!(!declarations.contains("namespace fx"));
    assert!(!declarations.contains("namespace mission"));
    assert!(!declarations.contains("namespace rank"));
    assert!(!declarations.contains("namespace overlay"));
}

#[test]
fn stable_mod_loads_when_all_nightly_features_are_disabled() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("stable_mod");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::write(
        mod_dir.join("mod.toml"),
        "id = \"stable_mod\"\nentry = \"main.ts\"\n",
    )
    .expect("write manifest");
    std::fs::write(
        mod_dir.join("main.ts"),
        "import { character } from \"oppw4\"; export const id = character.find(\"zoro\").character?.id;",
    )
    .expect("write script");
    let runtime = LtsdkRuntime::new(
        LtsdkRuntimeOptions::new(temp.path().join("cache"))
            .with_nightly_features(NightlyFeatures::all_disabled()),
    )
    .expect("create runtime");

    let snapshot = runtime.load_mod_dir(&mod_dir).expect("load stable mod");

    assert_eq!(snapshot.id, "stable_mod");
}

#[test]
fn typescript_overlay_tabs_are_namespaced_and_actions_are_filtered_by_mod() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("mods").join("overlay_status");
    let example_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("typescript")
        .join("overlay_status");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::copy(example_dir.join("mod.toml"), mod_dir.join("mod.toml")).expect("copy manifest");
    std::fs::copy(example_dir.join("main.ts"), mod_dir.join("main.ts")).expect("copy entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    runtime.load_mod_dir(&mod_dir).expect("load overlay mod");
    assert!(ltsdk::overlay::snapshot().iter().any(|registered| {
        registered.owner == "overlay_status" && registered.tab.id == "status"
    }));

    runtime
        .emit_overlay_action(&ltsdk::overlay::OverlayAction {
            owner: "another_mod".to_string(),
            tab_id: "status".to_string(),
            widget_id: "ping".to_string(),
            number_value: None,
            checked: None,
        })
        .expect("emit foreign action");
    runtime
        .emit_overlay_action(&ltsdk::overlay::OverlayAction {
            owner: "overlay_status".to_string(),
            tab_id: "status".to_string(),
            widget_id: "ping".to_string(),
            number_value: None,
            checked: None,
        })
        .expect("emit owned action");

    let status = runtime
        .vm()
        .call_function("overlay_status", "overlayStatus", Vec::new())
        .expect("read overlay status");
    assert_eq!(status["pings"], json!(1));

    ltsdk::overlay::unregister_tab("overlay_status", "status");
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn fx_settings_mod_applies_live_effect_configuration_from_overlay_controls() {
    let _guard = test_lock();
    fx::reset_for_test();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("mods").join("fx_settings");
    let example_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("typescript")
        .join("fx_settings");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::copy(example_dir.join("mod.toml"), mod_dir.join("mod.toml")).expect("copy manifest");
    std::fs::copy(example_dir.join("main.ts"), mod_dir.join("main.ts")).expect("copy entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    runtime
        .load_mod_dir(&mod_dir)
        .expect("load FX settings mod");
    let tab = ltsdk::overlay::snapshot()
        .into_iter()
        .find(|registered| registered.owner == "fx_settings" && registered.tab.id == "fx")
        .expect("FX settings tab");
    assert!(
        tab.tab
            .widgets
            .iter()
            .any(|widget| widget.kind == "number" && widget.id.as_deref() == Some("effect_id"))
    );
    assert!(
        tab.tab
            .widgets
            .iter()
            .any(|widget| widget.kind == "checkbox" && widget.id.as_deref() == Some("force"))
    );

    for (widget_id, number_value, checked) in [
        ("effect_id", Some(2911.0), None),
        ("speed", Some(1.25), None),
        ("loop_start", Some(0.2), None),
        ("loop_end", Some(2.4), None),
        ("force", None, Some(false)),
        ("apply", None, None),
    ] {
        runtime
            .emit_overlay_action(&ltsdk::overlay::OverlayAction {
                owner: "fx_settings".to_string(),
                tab_id: "fx".to_string(),
                widget_id: widget_id.to_string(),
                number_value,
                checked,
            })
            .expect("emit FX settings action");
    }

    let plan = fx::current_plan().expect("active debug effect");
    assert!(plan.enabled);
    assert_eq!(plan.effect_id, 2911);
    assert!(!plan.force_effect_id);
    assert_eq!(plan.animation_speed, 1.25);
    assert_eq!(plan.loop_start, 0.2);
    assert_eq!(plan.loop_end, 2.4);

    runtime
        .emit_overlay_action(&ltsdk::overlay::OverlayAction {
            owner: "fx_settings".to_string(),
            tab_id: "fx".to_string(),
            widget_id: "clear".to_string(),
            number_value: None,
            checked: None,
        })
        .expect("clear debug effect");
    assert!(!fx::current_plan().expect("disabled debug effect").enabled);

    ltsdk::overlay::unregister_tab("fx_settings", "fx");
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn fx_rgba_color_mod_arms_and_clears_color_from_overlay_controls() {
    let _guard = test_lock();
    fx::reset_for_test();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("mods").join("fx_rgba_color");
    let example_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("typescript")
        .join("fx_rgba_color");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::copy(example_dir.join("mod.toml"), mod_dir.join("mod.toml")).expect("copy manifest");
    std::fs::copy(example_dir.join("main.ts"), mod_dir.join("main.ts")).expect("copy entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    runtime.load_mod_dir(&mod_dir).expect("load RGBA FX mod");

    for (widget_id, number_value) in [
        ("effect_id", Some(2830.0)),
        ("r", Some(0.1)),
        ("g", Some(0.2)),
        ("b", Some(0.3)),
        ("a", Some(0.4)),
        ("apply", None),
    ] {
        runtime
            .emit_overlay_action(&ltsdk::overlay::OverlayAction {
                owner: "fx_rgba_color".to_string(),
                tab_id: "rgba".to_string(),
                widget_id: widget_id.to_string(),
                number_value,
                checked: None,
            })
            .expect("emit RGBA action");
    }

    let armed = runtime
        .vm()
        .call_function("fx_rgba_color", "rgbaStatus", Vec::new())
        .expect("read armed status");
    assert_eq!(armed["effectId"], json!(2830));
    for (channel, expected) in [("r", 0.1), ("g", 0.2), ("b", 0.3), ("a", 0.4)] {
        let actual = armed["color"][channel].as_f64().expect("RGBA channel");
        assert!((actual - expected).abs() < 0.000_001);
    }
    assert!(armed["status"].as_str().unwrap().contains("layout"));

    runtime
        .emit_overlay_action(&ltsdk::overlay::OverlayAction {
            owner: "fx_rgba_color".to_string(),
            tab_id: "rgba".to_string(),
            widget_id: "reset".to_string(),
            number_value: None,
            checked: None,
        })
        .expect("reset RGBA request");
    let cleared = runtime
        .vm()
        .call_function("fx_rgba_color", "rgbaStatus", Vec::new())
        .expect("read cleared status");
    assert_eq!(cleared["status"], json!("Cleared"));

    ltsdk::overlay::unregister_tab("fx_rgba_color", "rgba");
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn rank_counter_contracts_use_vanilla_count_and_time_for_the_active_mission() {
    use ltsdk::mission::{DifficultyId, MissionMode, MissionSnapshot};
    use ltsdk::rank::{RankCounterKind, RankCounterSource};

    let _guard = test_lock();
    game::set_context(GameContext::default());
    let count = RankCounterCreate::call(
        serde_json::from_value(json!({ "name": "kills", "type": "count" }))
            .expect("create count input"),
    )
    .expect("create count counter");
    let time = RankCounterCreate::call(
        serde_json::from_value(
            json!({ "name": "clear_time", "type": "time", "source": "vanilla" }),
        )
        .expect("create time input"),
    )
    .expect("create time counter");

    ltsdk::rank::begin_mission(MissionSnapshot {
        sequence: 7,
        id: "mission_0035".to_string(),
        runtime_id: 35,
        mode: MissionMode::FreeLog,
        difficulty: DifficultyId::Hard,
    });

    let count_configured = RankCounterUseRequirements::call(
        serde_json::from_value(json!({
            "counter": count,
            "requirements": { "c": 500, "b": 750, "a": 1000, "s": 1300, "sPlus": 1600 }
        }))
        .expect("count requirements input"),
    )
    .expect("configure count");
    let time_configured = RankCounterUseRequirements::call(
        serde_json::from_value(json!({
            "counter": time,
            "requirements": { "c": 1200, "b": 900, "a": 720, "s": 600, "sPlus": 480 }
        }))
        .expect("time requirements input"),
    )
    .expect("configure time");

    assert!(count_configured.accepted, "{:?}", count_configured.reason);
    assert!(time_configured.accepted, "{:?}", time_configured.reason);
    let count_snapshot = count_configured.snapshot.expect("count snapshot");
    let time_snapshot = time_configured.snapshot.expect("time snapshot");
    assert_eq!(count_snapshot.counter.kind, RankCounterKind::Count);
    assert_eq!(time_snapshot.counter.kind, RankCounterKind::Time);
    assert_eq!(count_snapshot.counter.source, RankCounterSource::Vanilla);
    assert_eq!(time_snapshot.counter.source, RankCounterSource::Vanilla);
    assert!(count_snapshot.in_use);
    assert!(time_snapshot.in_use);

    ltsdk::rank::end_mission(7);
    let current = RankCounterCurrent::call(
        serde_json::from_value(json!({ "counter": count })).expect("current input"),
    )
    .expect("read frozen counter");
    assert_eq!(
        current.snapshot.expect("frozen snapshot").phase,
        ltsdk::rank::RankCounterPhase::Frozen
    );
}
#[test]
fn runtime_configures_rank_counter_from_mission_start_callback() {
    use ltsdk::contracts::MissionStartPayload;
    use ltsdk::mission::{DifficultyId, MissionMode, MissionSnapshot};

    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("mods").join("custom_rank_counter");
    let example_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("typescript")
        .join("custom_rank_counter");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::copy(example_dir.join("mod.toml"), mod_dir.join("mod.toml")).expect("copy manifest");
    std::fs::copy(example_dir.join("main.ts"), mod_dir.join("main.ts")).expect("copy entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    runtime
        .load_mod_dir(&mod_dir)
        .expect("load rank counter mod");
    let mission = MissionSnapshot {
        sequence: 42,
        id: "mission_0035".to_string(),
        runtime_id: 35,
        mode: MissionMode::FreeLog,
        difficulty: DifficultyId::Hard,
    };
    ltsdk::rank::begin_mission(mission.clone());
    runtime
        .emit_mission_start(&MissionStartPayload { mission })
        .expect("emit mission start");

    let output = runtime
        .vm()
        .call_function("custom_rank_counter", "counterStatus", Vec::new())
        .expect("read counter status");

    assert_eq!(output["count"]["accepted"], json!(true));
    assert_eq!(output["time"]["accepted"], json!(true));
    assert_eq!(
        output["count"]["snapshot"]["counter"]["type"],
        json!("count")
    );
    assert_eq!(output["time"]["snapshot"]["counter"]["type"], json!("time"));
    assert_eq!(
        output["count"]["snapshot"]["counter"]["source"],
        json!("vanilla")
    );
    assert_eq!(
        output["time"]["snapshot"]["counter"]["source"],
        json!("vanilla")
    );
    assert_eq!(output["count"]["snapshot"]["inUse"], json!(true));
    assert_eq!(output["time"]["snapshot"]["inUse"], json!(true));

    ltsdk::rank::end_mission(42);
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn fx_add_and_clear_named_effect() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    fx::reset_for_test();

    let output = FxAdd::call(
        serde_json::from_value(json!([
            "aura_zoro",
            {
                "effectId": 2830,
                "force": true,
                "timing": {
                    "speed": 0.6,
                    "loopStart": 0.1,
                    "loopEnd": 1.9
                }
            }
        ]))
        .unwrap(),
    )
    .expect("add named effect");

    assert!(output.accepted);
    assert_eq!(output.name, "aura_zoro");
    assert_eq!(output.effect_id, 2830);
    assert!(output.installed.is_none());
    assert!(output.reason.is_none());

    let plan = fx::current_plan().expect("fx plan");
    assert!(plan.enabled);
    assert_eq!(plan.effect_id, 2830);
    assert_eq!(plan.target, fx::FxTarget::All);
    assert!(plan.force_effect_id);
    assert_eq!(plan.animation_speed, 0.6);
    assert_eq!(plan.loop_start, 0.1);
    assert_eq!(plan.loop_end, 1.9);
    assert!(plan.required_character_ids.is_empty());

    let cleared = FxClear::call(serde_json::from_value(json!("aura_zoro")).unwrap())
        .expect("clear named effect");

    assert!(cleared.accepted);
    assert_eq!(cleared.name, "aura_zoro");
    assert!(!fx::current_plan().expect("fx plan after clear").enabled);
}
#[test]
fn fx_set_aura_registers_runtime_plan() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    fx::reset_for_test();

    let output = FxSetAura::call(
        serde_json::from_value(json!({
            "effectId": 2830,
            "target": "localPlayer",
            "force": true,
            "timing": {
                "speed": 0.6,
                "loopStart": 0.1,
                "loopEnd": 1.9
            }
        }))
        .unwrap(),
    )
    .expect("set aura");

    assert!(output.accepted);
    assert_eq!(output.effect_id, 2830);
    assert_eq!(output.target, "localPlayer");
    assert!(output.installed.is_none());
    assert!(output.reason.is_none());

    let plan = fx::current_plan().expect("fx plan");
    assert!(plan.enabled);
    assert_eq!(plan.effect_id, 2830);
    assert_eq!(plan.target, fx::FxTarget::LocalPlayer);
    assert!(plan.force_effect_id);
    assert_eq!(plan.animation_speed, 0.6);
    assert_eq!(plan.loop_start, 0.1);
    assert_eq!(plan.loop_end, 1.9);
    assert!(plan.required_character_ids.is_empty());
}

#[test]
fn fx_set_aura_accepts_character_target() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    fx::reset_for_test();

    let output = FxSetAura::call(
        serde_json::from_value(json!({
            "effectId": 2830,
            "target": "zoro"
        }))
        .unwrap(),
    )
    .expect("set aura character target");

    assert!(output.accepted);
    assert_eq!(output.effect_id, 2830);
    assert_eq!(output.target, "zoro");

    let plan = fx::current_plan().expect("fx plan");
    assert_eq!(plan.effect_id, 2830);
    assert_eq!(
        plan.target,
        fx::FxTarget::Character {
            id: "zoro".to_string(),
            runtime_id: 1
        }
    );
    assert_eq!(plan.required_character_ids, vec![1]);
}
#[test]
fn fx_disable_aura_clears_runtime_plan() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    fx::reset_for_test();
    FxSetAura::call(serde_json::from_value(json!({ "effectId": 42 })).unwrap()).expect("set aura");

    let output =
        FxDisableAura::call(serde_json::from_value(json!({})).unwrap()).expect("disable aura");

    assert!(output.accepted);
    assert!(!fx::current_plan().expect("fx plan after disable").enabled);
}

#[test]
fn fx_set_rgba_color_clamps_and_arms_local_player_request() {
    let _guard = test_lock();
    fx::reset_for_test();

    let output = FxSetRgbaColor::call(
        serde_json::from_value(json!({
            "effectId": 2830,
            "target": "localPlayer",
            "color": { "r": -1.0, "g": 0.25, "b": 2.0, "a": 1.0 }
        }))
        .unwrap(),
    )
    .expect("set RGBA color");

    assert!(!output.accepted);
    assert!(!output.applied);
    assert_eq!(output.effect_id, 2830);
    assert_eq!(output.target, "localPlayer");
    let color = output.color.expect("normalized color");
    assert_eq!(color.r, 0.0);
    assert_eq!(color.g, 0.25);
    assert_eq!(color.b, 1.0);
    assert_eq!(color.a, 1.0);
    assert!(output.reason.expect("diagnostic reason").contains("layout"));
}

#[test]
fn fx_set_rgba_color_rejects_non_local_target() {
    let _guard = test_lock();
    fx::reset_for_test();

    let output = FxSetRgbaColor::call(
        serde_json::from_value(json!({
            "effectId": 2830,
            "target": "all",
            "color": { "r": 1.0, "g": 0.0, "b": 0.0, "a": 1.0 }
        }))
        .unwrap(),
    )
    .expect("reject RGBA target");

    assert!(!output.accepted);
    assert!(!output.applied);
    assert!(
        output
            .reason
            .expect("target reason")
            .contains("localPlayer")
    );
}

#[test]
fn fx_clear_rgba_color_clears_armed_request() {
    let _guard = test_lock();
    fx::reset_for_test();

    let output = FxClearRgbaColor::call(serde_json::from_value(json!({})).unwrap())
        .expect("clear RGBA color");

    assert!(output.accepted);
    assert!(!output.applied);
    assert!(output.reason.is_none());
}
#[test]
fn character_find_accepts_canonical_id_and_alias() {
    let zoro = CharacterFind::call(serde_json::from_value(json!({ "id": "zoro" })).unwrap())
        .expect("find zoro")
        .character
        .expect("zoro exists");
    let alias = CharacterFind::call(serde_json::from_value(json!({ "id": "zorro" })).unwrap())
        .expect("find alias")
        .character
        .expect("zorro alias exists");
    let string_input = CharacterFind::call(serde_json::from_value(json!("whitebeard")).unwrap())
        .expect("find string alias")
        .character
        .expect("whitebeard alias exists");

    assert_eq!(zoro.id, "zoro");
    assert_eq!(alias.id, "zoro");
    assert_eq!(string_input.id, "newgate");
    assert_eq!(zoro.moveset.expect("zoro moveset").entry, 69);
    assert!(
        zoro.costumes
            .iter()
            .any(|costume| costume.id == "default" && costume.asset_stem == "MPLC001_Zoro")
    );
    assert!(
        zoro.costumes
            .iter()
            .any(|costume| costume.id == "nw" && costume.asset_stem == "MVAR001_Zoro_NW")
    );
    assert!(
        zoro.costumes
            .iter()
            .any(|costume| costume.id == "wa" && costume.asset_stem == "MDLC038_Zoro_Wa")
    );

    let whitebeard =
        CharacterFind::call(serde_json::from_value(json!({ "id": "whitebeard" })).unwrap())
            .expect("find whitebeard")
            .character
            .expect("whitebeard exists");
    assert_eq!(whitebeard.id, "newgate");
    assert_eq!(whitebeard.moveset.expect("whitebeard moveset").entry, 80);
    assert!(
        whitebeard
            .costumes
            .iter()
            .any(|costume| costume.id == "default" && costume.asset_stem == "MPLC012_Newgate")
    );
}

#[test]
fn character_list_uses_imported_bank_and_filters() {
    let output = CharacterList::call(
        serde_json::from_value(json!({
            "playableOnly": true,
            "withMovesetsOnly": true,
            "query": "white"
        }))
        .unwrap(),
    )
    .expect("list characters");

    assert!(!output.characters.is_empty());
    assert!(
        output
            .characters
            .iter()
            .any(|character| character.id == "newgate")
    );
    assert!(
        output
            .characters
            .iter()
            .all(|character| character.playable_id.is_some() && character.moveset.is_some())
    );
}

#[test]
fn rdb_replace_accepts_known_target_and_payload() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::write(mods_root.join("hair.g1t"), [1, 2, 3, 4]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = RdbReplace::call(
        serde_json::from_value(json!({
            "target": "MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t",
            "payload": "hair.g1t"
        }))
        .unwrap(),
    )
    .expect("replace rdb target");

    assert!(output.accepted);
    assert_eq!(
        output.target,
        "MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t"
    );
    assert_eq!(output.payload_size, Some(4));
    assert!(output.target_hash.is_some());
}

#[test]
fn payload_read_returns_native_bytes() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::write(mods_root.join("payload.bin"), [5, 8, 13, 21]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = PayloadRead::call(
        serde_json::from_value(json!({
            "payload": "payload.bin"
        }))
        .unwrap(),
    )
    .expect("read payload");

    assert_eq!(output.payload, "payload.bin");
    assert_eq!(output.bytes.as_slice(), [5, 8, 13, 21]);
}

#[test]
fn rdb_replace_rejects_payloads_that_escape_mods_root() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = RdbReplace::call(
        serde_json::from_value(json!({
            "target": "MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t",
            "payload": "../hair.g1t"
        }))
        .unwrap(),
    )
    .expect("reject escaping rdb payload");

    assert!(!output.accepted);
    assert_eq!(
        output.reason.as_deref(),
        Some("payload must not escape mods/")
    );
    assert_eq!(rdb::replacement_count(), 0);
}

#[test]
fn rdb_replace_rejects_absolute_payloads() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    let absolute_payload = mods_root.join("hair.g1t");
    std::fs::write(&absolute_payload, [1, 2, 3, 4]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = RdbReplace::call(
        serde_json::from_value(json!({
            "target": "MPR_Bound_Character_MPLC012Newgate_hair_kidsalb.g1t",
            "payload": absolute_payload.to_string_lossy().to_string()
        }))
        .unwrap(),
    )
    .expect("reject absolute rdb payload");

    assert!(!output.accepted);
    assert_eq!(
        output.reason.as_deref(),
        Some("payload must be relative to mods/")
    );
    assert_eq!(rdb::replacement_count(), 0);
}

#[test]
fn costume_list_returns_costume_slots_and_texture_metadata() {
    let output = CostumeList::call(
        serde_json::from_value(json!({
            "characterId": "big_mom",
            "slot": "default"
        }))
        .unwrap(),
    )
    .expect("list big mom costume data");

    assert_eq!(output.character_id, "linlin");
    assert!(output.reason.is_none());
    assert_eq!(output.costumes.len(), 1);
    let costume = &output.costumes[0];
    assert_eq!(costume.id, "default");
    assert_eq!(costume.asset_stem, "MPLC046_Linlin");
    assert!(costume.textures.iter().any(|texture| texture.part == "hair"
        && texture.usage == "albedo"
        && texture.name == "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"));
}
#[test]
fn costume_replace_resolves_texture_part_to_rdb_target() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::write(mods_root.join("linlin_hair.g1t"), [9, 8, 7, 6]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = CostumeReplace::call(
        serde_json::from_value(json!({
            "characterId": "big_mom",
            "slot": "default",
            "textures": [
                {
                    "part": "hair",
                    "usage": "albedo",
                    "payload": "linlin_hair.g1t"
                }
            ]
        }))
        .unwrap(),
    )
    .expect("replace costume texture");

    assert!(output.accepted);
    assert_eq!(output.character_id, "linlin");
    assert_eq!(output.replacements.len(), 1);
    assert_eq!(
        output.replacements[0].target,
        "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"
    );
}

#[test]
fn costume_replace_accepts_exact_file_escape_hatch() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::write(mods_root.join("custom.g1t"), [1, 3, 3, 7]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = CostumeReplace::call(
        serde_json::from_value(json!({
            "characterId": "big_mom",
            "slot": "default",
            "files": {
                "MPR_Bound_Character_MPLC046Linlin_skin_kidss4m.g1t": "custom.g1t"
            }
        }))
        .unwrap(),
    )
    .expect("replace exact costume file");

    assert!(output.accepted);
    assert_eq!(output.replacements.len(), 1);
    assert_eq!(
        output.replacements[0].target,
        "MPR_Bound_Character_MPLC046Linlin_skin_kidss4m.g1t"
    );
}

#[test]
fn costume_replace_rejects_invalid_batch_without_partial_rdb_replacements() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::write(mods_root.join("linlin_hair.g1t"), [9, 8, 7, 6]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = CostumeReplace::call(
        serde_json::from_value(json!({
            "characterId": "big_mom",
            "slot": "default",
            "textures": [
                {
                    "part": "hair",
                    "usage": "albedo",
                    "payload": "linlin_hair.g1t"
                }
            ],
            "files": {
                "MPR_Bound_Character_MPLC046Linlin_skin_kidss4m.g1t": "missing.g1t"
            }
        }))
        .unwrap(),
    )
    .expect("reject invalid costume batch");

    assert!(!output.accepted);
    assert!(output.replacements.is_empty());
    assert!(
        output
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("payload not found"))
    );
    assert_eq!(rdb::replacement_count(), 0);
}
#[test]
fn moveset_replace_returns_planned_linkdata_target() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::write(mods_root.join("zoro.bin"), [1, 2, 3, 4]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = MovesetReplace::call(
        serde_json::from_value(json!({ "characterId": "zoro", "payload": "zoro.bin" })).unwrap(),
    )
    .expect("replace moveset");

    assert!(output.accepted);
    assert_eq!(output.character_id, "zoro");
    assert_eq!(output.linkdata_file.as_deref(), Some("LINKDATA_A"));
    assert_eq!(output.entry, Some(69));
    assert_eq!(output.payload_size, Some(4));
    assert_eq!(output.patch_count, Some(1));
}

#[test]
fn resolve_mod_payload_rejects_ambiguous_basename_matches() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mods_root = temp.path().join("mods");
    let first_mod = mods_root.join("first_mod");
    let second_mod = mods_root.join("second_mod");
    std::fs::create_dir_all(&first_mod).expect("create first mod");
    std::fs::create_dir_all(&second_mod).expect("create second mod");
    std::fs::write(first_mod.join("hair.g1t"), [1, 2, 3]).expect("write first payload");
    std::fs::write(second_mod.join("hair.g1t"), [4, 5, 6]).expect("write second payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        payload_roots: vec![first_mod, second_mod],
        ..GameContext::default()
    });

    let error = game::resolve_mod_payload("hair.g1t").expect_err("ambiguous payload");

    assert_eq!(
        error,
        "payload is ambiguous under discovered payload roots: hair.g1t"
    );
}
#[test]
fn moveset_replace_rejects_payloads_that_escape_mods_root() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let output = MovesetReplace::call(
        serde_json::from_value(json!({ "characterId": "zoro", "payload": "../zoro.bin" })).unwrap(),
    )
    .expect("replace moveset");

    assert!(!output.accepted);
    assert_eq!(
        output.reason.as_deref(),
        Some("payload must not escape mods/")
    );
}

#[test]
fn player_current_reads_active_character_from_game_context() {
    let _guard = test_lock();
    unsafe extern "system" fn active_character(
        _host_context: *mut std::ffi::c_void,
        out: *mut Oppw4ActiveCharacter,
    ) -> i32 {
        if out.is_null() {
            return -1;
        }
        unsafe {
            *out = Oppw4ActiveCharacter {
                runtime_id: 12,
                local_player: 0,
                sequence: 7,
                ..Oppw4ActiveCharacter::default()
            };
        }
        0
    }

    game::set_context(GameContext {
        active_character: Some(active_character),
        ..GameContext::default()
    });

    let output =
        PlayerCurrent::call(serde_json::from_value(json!({})).unwrap()).expect("current player");

    assert_eq!(output.current.runtime_id, Some(12));
    assert_eq!(output.current.sequence, 7);
    assert_eq!(
        output
            .current
            .character
            .as_ref()
            .map(|character| character.id.as_str()),
        Some("newgate")
    );
}

#[test]
fn player_callback_can_be_emitted_through_rustts() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");

    runtime
        .vm()
        .load_script(
            "listener",
            r#"
import { player } from "oppw4";

let current = "none";
player.onCharacterChanged(event => {
  current = event.currentCharacterId;
});
export function observed() {
  return current;
}
"#,
        )
        .expect("load listener");
    runtime
        .vm()
        .emit_callback::<PlayerCharacterChanged>(
            &serde_json::from_value(json!({
                "id": "zoro",
                "previousCharacterId": null,
                "currentCharacterId": "zoro",
                "slot": 0
            }))
            .unwrap(),
        )
        .expect("emit callback");
    let observed = runtime
        .vm()
        .call_function("listener", "observed", Vec::new())
        .expect("call observed");

    assert_eq!(observed, json!("zoro"));
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn difficulty_result_and_rewards_callbacks_are_emitted_through_rustts() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");

    runtime
        .vm()
        .load_script(
            "result_listener",
            r#"
import { difficulty, rank, rewards } from "oppw4";

let observed = { difficulty: "none", rank: -1, berry: -1, medals: 0 };
difficulty.onChanged(event => { observed.difficulty = event.current; });
rank.onResult(event => { observed.rank = event.result.finalGrade.rawSlot; });
rewards.onGranted(event => {
  observed.berry = event.rewards.berry ?? -1;
  observed.medals = event.rewards.medals.length;
});
export function status() { return observed; }
"#,
        )
        .expect("load result listener");

    runtime
        .emit_difficulty_changed(
            &serde_json::from_value::<DifficultyChangedPayload>(json!({
                "mission": {
                    "sequence": 7,
                    "id": "mission_0035",
                    "runtimeId": 35,
                    "mode": "freeLog",
                    "difficulty": "hard"
                },
                "previous": "normal",
                "current": "hard"
            }))
            .expect("difficulty payload"),
        )
        .expect("emit difficulty callback");
    runtime
        .emit_rank_result(
            &serde_json::from_value::<RankResultPayload>(json!({
                "result": {
                    "mission": null,
                    "missionRuntimeId": 35,
                    "state": 1,
                    "count": { "rawSlot": 4, "grade": "S" },
                    "time": { "rawSlot": 3, "grade": "A" },
                    "merge": { "rawSlot": 4, "grade": "S" },
                    "finalGrade": { "rawSlot": 5, "grade": "S+" },
                    "crewPoints": 180
                }
            }))
            .expect("rank result payload"),
        )
        .expect("emit rank result callback");
    runtime
        .emit_rewards_granted(
            &serde_json::from_value::<RewardsGrantedPayload>(json!({
                "rewards": {
                    "rank": { "rawSlot": 5, "grade": "S+" },
                    "berry": 321,
                    "crewPoints": 180,
                    "medals": [{ "itemId": 77, "amount": 2, "isNew": true }],
                    "result": null
                }
            }))
            .expect("rewards payload"),
        )
        .expect("emit rewards callback");

    let status = runtime
        .vm()
        .call_function("result_listener", "status", Vec::new())
        .expect("read result listener status");
    assert_eq!(
        status,
        json!({ "difficulty": "hard", "rank": 5, "berry": 321, "medals": 1 })
    );
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn runtime_loads_mod_toml_project_entry() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("mods").join("zoro_boot");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::write(
        mod_dir.join("mod.toml"),
        r#"id = "zoro_boot"
name = "Zoro Boot"
version = "0.1.0"
entry = "main.ts"
"#,
    )
    .expect("write mod manifest");
    std::fs::write(mod_dir.join("zoro.bin"), [1, 2, 3, 4]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(temp.path().join("mods")),
        ..GameContext::default()
    });
    std::fs::write(
        mod_dir.join("main.ts"),
        r#"
import { character, moveset, player } from "oppw4";

let current = "none";
const found = character.find({ id: "zoro" }).character;
const replacement = moveset.replace({ characterId: "zoro", payload: "zoro.bin" });
player.onCharacterChanged(event => {
  current = event.currentCharacterId;
});
export function bootStatus() {
  return `${found.id}:${replacement.entry}:${current}`;
}
"#,
    )
    .expect("write mod entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshot = runtime.load_mod_dir(&mod_dir).expect("load mod dir");
    runtime
        .vm()
        .emit_callback::<PlayerCharacterChanged>(
            &serde_json::from_value(json!({
                "id": "zoro",
                "previousCharacterId": null,
                "currentCharacterId": "zoro",
                "slot": 0
            }))
            .unwrap(),
        )
        .expect("emit callback");
    let status = runtime
        .vm()
        .call_function("zoro_boot", "bootStatus", Vec::new())
        .expect("call boot status");

    assert_eq!(snapshot.id, "zoro_boot");
    assert_eq!(status, json!("zoro:69:zoro"));
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn load_mod_dir_exposes_mod_payload_root_while_script_loads() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    let mod_dir = temp.path().join("external_mod");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::write(
        mod_dir.join("mod.toml"),
        r#"id = "external_payload"
entry = "main.ts"
"#,
    )
    .expect("write mod manifest");
    std::fs::write(mod_dir.join("hair.g1t"), [4, 3, 2, 1]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });
    std::fs::write(
        mod_dir.join("main.ts"),
        r#"
import { rdb } from "oppw4";

export function replaceLater() {
  const replacement = rdb.replace({
    target: "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
    payload: "hair.g1t",
  });
  return `${replacement.accepted}:${replacement.payloadSize}`;
}
"#,
    )
    .expect("write mod entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshot = runtime.load_mod_dir(&mod_dir).expect("load mod dir");
    assert_eq!(rdb::replacement_count(), 0);
    let status = runtime
        .vm()
        .call_function("external_payload", "replaceLater", Vec::new())
        .expect("call delayed replacement");

    assert_eq!(snapshot.id, "external_payload");
    assert_eq!(status, json!("true:4"));
    assert_eq!(rdb::replacement_count(), 1);
    assert!(game::context().payload_roots.contains(&mod_dir));
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn runtime_exposes_payload_read_as_uint8array() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mods_root = temp.path().join("mods");
    let mod_dir = temp.path().join("payload_reader");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::write(
        mod_dir.join("mod.toml"),
        r#"id = "payload_reader"
entry = "main.ts"
"#,
    )
    .expect("write mod manifest");
    std::fs::write(mod_dir.join("payload.bin"), [3, 1, 4, 1, 5]).expect("write payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });
    std::fs::write(
        mod_dir.join("main.ts"),
        r#"
import { payload } from "oppw4";

export function inspectPayload() {
  const info = payload.read({ payload: "payload.bin" });
  return {
    name: info.payload,
    isView: ArrayBuffer.isView(info.bytes),
    ctor: info.bytes.constructor.name,
    length: info.bytes.byteLength,
    sample: [info.bytes[0], info.bytes[2], info.bytes[4]],
  };
}
"#,
    )
    .expect("write mod entry");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    runtime.load_mod_dir(&mod_dir).expect("load mod dir");
    let output = runtime
        .vm()
        .call_function("payload_reader", "inspectPayload", Vec::new())
        .expect("inspect payload");

    assert_eq!(
        output,
        json!({
            "name": "payload.bin",
            "isView": true,
            "ctor": "Uint8Array",
            "length": 5,
            "sample": [3, 4, 5],
        })
    );
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn runtime_loads_costume_template_with_fake_payloads() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    let mod_dir = mods_root.join("big_mom_costume_patch");
    let example_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("examples")
        .join("typescript")
        .join("big_mom_costume_patch");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::copy(example_dir.join("mod.toml"), mod_dir.join("mod.toml")).expect("copy manifest");
    std::fs::copy(example_dir.join("main.ts"), mod_dir.join("main.ts")).expect("copy entry");
    std::fs::write(mod_dir.join("linlin_hair.g1t"), [1, 2, 3, 4]).expect("write hair payload");
    std::fs::write(mod_dir.join("linlin_skin.g1t"), [5, 6, 7, 8]).expect("write skin payload");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshot = runtime
        .load_mod_dir(&mod_dir)
        .expect("load costume template");

    assert_eq!(snapshot.id, "big_mom_costume_patch_ltsdk2");
    assert_eq!(rdb::replacement_count(), 2);
    runtime.shutdown().expect("shutdown runtime");
}
#[test]
fn load_mod_dir_does_not_add_payload_root_after_script_failure() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mod_dir = temp.path().join("mods").join("broken_mod");
    std::fs::create_dir_all(&mod_dir).expect("create mod dir");
    std::fs::write(
        mod_dir.join("mod.toml"),
        r#"id = "broken_mod"
entry = "main.ts"
"#,
    )
    .expect("write mod manifest");
    std::fs::write(mod_dir.join("main.ts"), "export function broken( {\n")
        .expect("write broken entry");
    game::set_context(GameContext {
        mods_root: Some(temp.path().join("mods")),
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let error = runtime
        .load_mod_dir(&mod_dir)
        .expect_err("broken script must fail");

    assert!(matches!(
        error,
        ltsdk::manifest::ModLoadError::LoadScript { .. }
    ));
    assert!(error.to_string().contains("broken_mod"));
    assert!(!game::context().payload_roots.contains(&mod_dir));
    runtime.shutdown().expect("shutdown runtime");
}
#[test]
fn runtime_loads_legacy_loose_rdb_mods_as_generated_scripts() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    let legacy_dir = mods_root.join("linlin_legacy").join("CharacterEditor");
    std::fs::create_dir_all(&legacy_dir).expect("create legacy dir");
    std::fs::write(
        legacy_dir.join("MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"),
        [4, 5, 6, 7],
    )
    .expect("write legacy target");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load legacy mods");
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].id, "legacy_linlin_legacy");
    assert_eq!(rdb::replacement_count(), 1);
    runtime.shutdown().expect("shutdown runtime");
}
#[test]
fn runtime_legacy_status_counts_only_accepted_rdb_replacements() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    let legacy_dir = mods_root.join("empty_legacy").join("CharacterEditor");
    std::fs::create_dir_all(&legacy_dir).expect("create legacy dir");
    std::fs::write(
        legacy_dir.join("MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t"),
        [],
    )
    .expect("write empty legacy target");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load legacy mods");
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].id, "legacy_empty_legacy");
    assert_eq!(rdb::replacement_count(), 0);
    runtime.shutdown().expect("shutdown runtime");
}
#[test]
fn runtime_loads_legacy_zip_rdb_mods_as_generated_scripts() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    let zip_path = mods_root.join("linlin_zip.zip");
    write_zip(
        &zip_path,
        &[(
            "CharacterEditor/MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
            &[8, 7, 6, 5][..],
        )],
    );
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load legacy zip mods");
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].id, "legacy_linlin_zip");
    assert_eq!(rdb::replacement_count(), 1);
    assert_zip_contains(&zip_path, ".ltsdk-generated/legacy_linlin_zip.ts");
    assert_no_cached_payload_root(temp.path(), "linlin_zip");
    assert_no_repacked_zip_cache(temp.path(), "linlin_zip.ltsdk.zip");
    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn runtime_loads_zip_project_mods_with_cached_payload_roots() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    reset_rdb_for_test(temp.path());
    let mods_root = temp.path().join("mods");
    std::fs::create_dir_all(&mods_root).expect("create mods root");
    let zip_path = mods_root.join("linlin_project.zip");
    write_zip(
        &zip_path,
        &[
            (
                "mod.toml",
                br#"id = "linlin_project"
entry = "main.ts"
"#,
            ),
            (
                "main.ts",
                br#"
import { rdb } from "oppw4";

const replacement = rdb.replace({
  target: "MPR_Bound_Character_MPLC046Linlin_hair_kidsalb.g1t",
  payload: "linlin_hair.g1t",
});
export function bootStatus() {
  return `${replacement.accepted}:${replacement.payloadSize}`;
}
"#,
            ),
            ("assets/linlin_hair.g1t", &[9, 8, 7, 6][..]),
        ],
    );
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load zipped project mod");
    assert_eq!(snapshots.len(), 1);
    assert_eq!(snapshots[0].id, "linlin_project");
    assert_eq!(rdb::replacement_count(), 1);
    assert!(
        game::context()
            .payload_roots
            .iter()
            .any(|root| root.ends_with("linlin_project")),
        "zipped project payload root should point at discovery cache"
    );
    runtime.shutdown().expect("shutdown runtime");
}
#[test]
fn load_mods_from_root_skips_broken_script_and_keeps_loading_valid_mods() {
    let _guard = test_lock();
    let temp = tempdir().expect("create temp dir");
    let mods_root = temp.path().join("mods");
    let sentinel = temp.path().join("sentinel_payload_root");
    std::fs::create_dir_all(&sentinel).expect("create sentinel root");
    write_test_mod(mods_root.join("good_mod"), "good_mod", "good");
    let broken_dir = mods_root.join("broken_mod");
    std::fs::create_dir_all(&broken_dir).expect("create mod dir");
    std::fs::write(
        broken_dir.join("mod.toml"),
        r#"id = "broken_mod"
entry = "main.ts"
"#,
    )
    .expect("write mod manifest");
    std::fs::write(broken_dir.join("main.ts"), "export function broken( {\n")
        .expect("write broken entry");
    game::set_context(GameContext {
        mods_root: Some(mods_root),
        payload_roots: vec![sentinel.clone()],
        ..GameContext::default()
    });

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("broken discovered mod should be skipped");

    assert_eq!(
        snapshots
            .iter()
            .map(|snapshot| snapshot.id.as_str())
            .collect::<Vec<_>>(),
        vec!["good_mod"]
    );

    assert!(game::context().payload_roots.contains(&sentinel));
    runtime.shutdown().expect("shutdown runtime");
}
#[test]
fn runtime_loads_all_mods_from_root_mods_directory() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    write_test_mod(temp.path().join("mods").join("b_mod"), "b_mod", "b");
    write_test_mod(temp.path().join("mods").join("a_mod"), "a_mod", "a");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load discovered mods");

    assert_eq!(
        snapshots
            .iter()
            .map(|snapshot| snapshot.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a_mod", "b_mod"]
    );

    runtime.shutdown().expect("shutdown runtime");
}

#[test]
fn runtime_loads_more_than_default_rustts_script_limit() {
    let _guard = test_lock();
    game::set_context(GameContext::default());
    let temp = tempdir().expect("create temp dir");
    for index in 0..40 {
        let id = format!("bulk_mod_{index:02}");
        write_test_mod(temp.path().join("mods").join(&id), &id, &id);
    }

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load discovered mods");

    assert_eq!(snapshots.len(), 40);
    assert_eq!(snapshots[0].id, "bulk_mod_00");
    assert_eq!(snapshots[39].id, "bulk_mod_39");
    runtime.shutdown().expect("shutdown runtime");
}
fn write_test_mod(path: std::path::PathBuf, id: &str, tag: &str) {
    std::fs::create_dir_all(&path).expect("create mod dir");
    std::fs::write(
        path.join("mod.toml"),
        format!("[mod]\nid = \"{id}\"\nentry = \"main.ts\"\n"),
    )
    .expect("write manifest");
    std::fs::write(
        path.join("main.ts"),
        format!(
            r#"
import {{ character }} from "oppw4";

const found = character.find("zoro").character;
export function tag() {{
  return "{tag}:" + found.id;
}}
"#
        ),
    )
    .expect("write main");
}

fn assert_zip_contains(path: &std::path::Path, expected: &str) {
    let file = std::fs::File::open(path).expect("zip file");
    let mut archive = zip::ZipArchive::new(file).expect("zip archive");
    assert!(archive.by_name(expected).is_ok(), "missing {expected}");
}

fn assert_no_repacked_zip_cache(root: &std::path::Path, file_name: &str) {
    let cached_zip = root.join("cache").join("discovery").join(file_name);
    assert!(
        !cached_zip.exists(),
        "discovery must rewrite the original zip, not cache {}",
        cached_zip.display()
    );
}

fn assert_no_cached_payload_root(root: &std::path::Path, zip_stem: &str) {
    let payload_root = root.join("cache").join("discovery").join(zip_stem);
    assert!(
        !payload_root.exists(),
        "legacy zip payloads must not be copied to discovery cache: {}",
        payload_root.display()
    );
}
fn write_zip(path: &std::path::Path, entries: &[(&str, &[u8])]) {
    let file = std::fs::File::create(path).expect("zip file");
    let mut writer = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default();
    for (name, bytes) in entries {
        writer.start_file(*name, options).expect("start zip file");
        use std::io::Write as _;
        writer.write_all(bytes).expect("write zip bytes");
    }
    writer.finish().expect("finish zip");
}
