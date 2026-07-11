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

pub(super) fn enhance_generated_sdk(output_dir: &Path) -> Result<(), VmError> {
    let declarations_path = output_dir.join("rustts.d.ts");
    let sdk_path = output_dir.join("rustts.sdk.ts");

    let declarations = replace_required(
        fs::read_to_string(&declarations_path)?,
        HANDLE_TYPE,
        ENHANCED_HANDLE_TYPE,
        "rank counter declaration",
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
