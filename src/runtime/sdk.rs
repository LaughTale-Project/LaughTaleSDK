use rustts::VmError;
use std::fs;
use std::path::Path;

const HANDLE_TYPE: &str = "type RankCounterHandle = { counterId: number; name: string; type: RankCounterKind; source: RankCounterSource; };";
const ENHANCED_HANDLE_TYPE: &str = "type RankCounterHandle = { counterId: number; name: string; type: RankCounterKind; source: RankCounterSource; useRequirements(requirements: RankRequirements): RankCounterMutationOutput; current(): RankCounterMutationOutput; };";

pub(super) const RANK_PRELUDE: &str = r#"
import { rank as __ltsdkRank } from "oppw4";
const __ltsdkCreateCounter = __ltsdkRank.createCounter;
__ltsdkRank.createCounter = input => {
  const counter = __ltsdkCreateCounter(input);
  Object.defineProperties(counter, {
    useRequirements: {
      enumerable: false,
      value: requirements => __ltsdkRank.counter.useRequirements({ counter, requirements }),
    },
    current: {
      enumerable: false,
      value: () => __ltsdkRank.counter.current({ counter }),
    },
  });
  return counter;
};
"#;

pub(super) const FX_PRELUDE: &str = r#"
import { fx as __ltsdkFx } from "oppw4";
const __ltsdkAddEffect = __ltsdkFx.add;
__ltsdkFx.add = (name, config) => __ltsdkAddEffect([name, config]);
"#;

pub(super) fn overlay_prelude(mod_id: &str) -> String {
    let owner = serde_json::to_string(mod_id).expect("mod id is serializable");
    format!(
        r#"
import {{ overlay as __ltsdkOverlay }} from "oppw4";
const __ltsdkRegisterTab = __ltsdkOverlay.registerTab;
const __ltsdkUnregisterTab = __ltsdkOverlay.unregisterTab;
const __ltsdkOnAction = __ltsdkOverlay.onAction;
__ltsdkOverlay.registerTab = tab => __ltsdkRegisterTab({{ owner: {owner}, tab }});
__ltsdkOverlay.unregisterTab = tabId => __ltsdkUnregisterTab({{ owner: {owner}, tabId }});
__ltsdkOverlay.onAction = handler => __ltsdkOnAction(action => {{
  if (action.owner === {owner}) handler(action);
}});
"#
    )
}

pub(super) fn enhance_generated_sdk(output_dir: &Path) -> Result<(), VmError> {
    let declarations_path = output_dir.join("rustts.d.ts");
    let sdk_path = output_dir.join("rustts.sdk.ts");

    let declarations = replace_required(
        fs::read_to_string(&declarations_path)?,
        HANDLE_TYPE,
        ENHANCED_HANDLE_TYPE,
        "rank counter declaration",
    )?;
    let declarations = replace_required(
        declarations,
        "  export function registerTab(input: OverlayRegisterTabInput): OverlayMutationOutput;",
        "  export function registerTab(tab: OverlayTab): OverlayMutationOutput;",
        "overlay.registerTab declaration",
    )?;
    let declarations = replace_required(
        declarations,
        "  export function unregisterTab(input: OverlayUnregisterTabInput): OverlayMutationOutput;",
        "  export function unregisterTab(tabId: string): OverlayMutationOutput;",
        "overlay.unregisterTab declaration",
    )?;
    let declarations = replace_required(
        declarations,
        "  export function add(input: FxAddInput): FxAddOutput;",
        "  export function add(name: string, config: FxEffectInput): FxAddOutput;",
        "fx.add declaration",
    )?;
    fs::write(declarations_path, declarations)?;

    let sdk = replace_required(
        fs::read_to_string(&sdk_path)?,
        HANDLE_TYPE,
        ENHANCED_HANDLE_TYPE,
        "rank counter SDK type",
    )?;
    let sdk = replace_required(
        sdk,
        "  registerTab(input: OverlayRegisterTabInput): OverlayMutationOutput {\n    return __hostCall<OverlayMutationOutput>(\"overlay.registerTab\", input);\n  },",
        "  registerTab(tab: OverlayTab): OverlayMutationOutput {\n    return __hostCall<OverlayMutationOutput>(\"overlay.registerTab\", { owner: \"__generated_sdk__\", tab });\n  },",
        "overlay.registerTab SDK wrapper",
    )?;
    let sdk = replace_required(
        sdk,
        "  unregisterTab(input: OverlayUnregisterTabInput): OverlayMutationOutput {\n    return __hostCall<OverlayMutationOutput>(\"overlay.unregisterTab\", input);\n  },",
        "  unregisterTab(tabId: string): OverlayMutationOutput {\n    return __hostCall<OverlayMutationOutput>(\"overlay.unregisterTab\", { owner: \"__generated_sdk__\", tabId });\n  },",
        "overlay.unregisterTab SDK wrapper",
    )?;
    let sdk = replace_required(
        sdk,
        "  add(input: FxAddInput): FxAddOutput {\n    return __hostCall<FxAddOutput>(\"fx.add\", input);\n  },",
        "  add(name: string, config: FxEffectInput): FxAddOutput {\n    return __hostCall<FxAddOutput>(\"fx.add\", [name, config]);\n  },",
        "fx.add SDK wrapper",
    )?;
    let sdk = replace_required(
        sdk,
        "  createCounter(input: RankCounterCreateInput): RankCounterHandle {\n    return __hostCall<RankCounterHandle>(\"rank.createCounter\", input);\n  },",
        "  createCounter(input: RankCounterCreateInput): RankCounterHandle {\n    const counter = __hostCall<RankCounterHandle>(\"rank.createCounter\", input);\n    Object.defineProperties(counter, {\n      useRequirements: { enumerable: false, value: (requirements: RankRequirements) => __hostCall<RankCounterMutationOutput>(\"rank.counter.useRequirements\", { counter, requirements }) },\n      current: { enumerable: false, value: () => __hostCall<RankCounterMutationOutput>(\"rank.counter.current\", { counter }) },\n    });\n    return counter;\n  },",
        "rank.createCounter SDK wrapper",
    )?;
    fs::write(sdk_path, sdk)?;
    Ok(())
}

fn replace_required(
    source: String,
    needle: &str,
    replacement: &str,
    label: &str,
) -> Result<String, VmError> {
    if !source.contains(needle) {
        return Err(VmError::Execution {
            details: format!("generated SDK is missing {label}"),
        });
    }
    Ok(source.replace(needle, replacement))
}
