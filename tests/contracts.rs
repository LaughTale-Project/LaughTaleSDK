use ltsdk::contracts::{
    CharacterFind, CharacterList, MovesetReplace, PlayerCharacterChanged, PlayerCurrent,
};
use ltsdk::ffi::Oppw4ActiveCharacter;
use ltsdk::game::{self, GameContext};
use ltsdk::runtime::{LtsdkRuntime, LtsdkRuntimeOptions};
use serde_json::json;
use tempfile::tempdir;
use ts_embed_vm::HostFunction;

#[test]
fn generated_sdk_exposes_ltsdk_contracts() {
    let temp = tempdir().expect("create temp dir");
    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let generated = temp.path().join("generated");

    runtime
        .write_sdk_files(&generated)
        .expect("write SDK files");
    let sdk = std::fs::read_to_string(generated.join("tsvm.sdk.ts")).expect("read SDK");
    let dts = std::fs::read_to_string(generated.join("tsvm.d.ts")).expect("read dts");

    assert!(sdk.contains("find(input: CharacterFindInput): CharacterFindOutput"));
    assert!(sdk.contains("list(input: CharacterListInput): CharacterListOutput"));
    assert!(sdk.contains("replace(input: MovesetReplaceInput): MovesetReplaceOutput"));
    assert!(sdk.contains("current(input: PlayerCurrentInput): PlayerCurrentOutput"));
    assert!(sdk.contains(
        "onCharacterChanged(handler: HostEventHandler<\"player.characterChanged\">): void"
    ));
    assert!(sdk.contains("onTick(handler: HostEventHandler<\"game.tick\">): void"));
    assert!(dts.contains("type CharacterFindInput"));

    runtime.shutdown().expect("shutdown runtime");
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

    assert_eq!(zoro.id, "zoro");
    assert_eq!(alias.id, "zoro");
    assert_eq!(zoro.moveset.expect("zoro moveset").entry, 69);

    let whitebeard =
        CharacterFind::call(serde_json::from_value(json!({ "id": "whitebeard" })).unwrap())
            .expect("find whitebeard")
            .character
            .expect("whitebeard exists");
    assert_eq!(whitebeard.id, "newgate");
    assert_eq!(whitebeard.moveset.expect("whitebeard moveset").entry, 80);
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

    assert!(output.characters.len() >= 1);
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
fn moveset_replace_returns_planned_linkdata_target() {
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
fn moveset_replace_rejects_payloads_that_escape_mods_root() {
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
fn player_callback_can_be_emitted_through_tsvm() {
    let temp = tempdir().expect("create temp dir");
    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");

    runtime
        .vm()
        .load_script(
            "listener",
            r#"
let current = "none";
ctx.on("player.characterChanged", event => {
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
fn runtime_loads_mod_toml_project_entry() {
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
    std::fs::write(
        mod_dir.join("main.ts"),
        r#"
let current = "none";
const found = character.find({ id: "zoro" }).character;
const replacement = moveset.replace({ characterId: "zoro", payload: "zoro.bin" });
ctx.on("player.characterChanged", event => {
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
fn runtime_loads_all_mods_from_root_mods_directory() {
    let temp = tempdir().expect("create temp dir");
    write_test_mod(temp.path().join("mods").join("b_mod"), "b_mod", "b");
    write_test_mod(temp.path().join("mods").join("a_mod"), "a_mod", "a");

    let runtime = LtsdkRuntime::new(LtsdkRuntimeOptions::new(temp.path().join("cache")))
        .expect("create runtime");
    let snapshots = runtime
        .load_mods_from_root(temp.path())
        .expect("load discovered mods");
    let a = runtime
        .vm()
        .call_function("a_mod", "tag", Vec::new())
        .expect("call a");
    let b = runtime
        .vm()
        .call_function("b_mod", "tag", Vec::new())
        .expect("call b");

    assert_eq!(
        snapshots
            .iter()
            .map(|snapshot| snapshot.id.as_str())
            .collect::<Vec<_>>(),
        vec!["a_mod", "b_mod"]
    );
    assert_eq!(a, json!("a:zoro"));
    assert_eq!(b, json!("b:zoro"));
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
const found = character.find({{ id: "zoro" }}).character;
export function tag() {{
  return "{tag}:" + found.id;
}}
"#
        ),
    )
    .expect("write main");
}
