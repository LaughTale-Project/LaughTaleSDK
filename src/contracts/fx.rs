use crate::fx::{self, FxAuraPlan, FxTarget};
use serde::{Deserialize, Serialize};
use ts_embed_vm::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxAuraTimingInput {
    pub speed: Option<f32>,
    pub loop_start: Option<f32>,
    pub loop_end: Option<f32>,
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxSetAuraInput {
    pub effect_id: Option<u32>,
    pub preset: Option<String>,
    pub target: Option<String>,
    pub force: Option<bool>,
    pub timing: Option<FxAuraTimingInput>,
    pub required_character_ids: Option<Vec<u16>>,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxSetAuraOutput {
    pub accepted: bool,
    pub effect_id: u32,
    pub target: String,
    pub installed: Option<bool>,
    pub reason: Option<String>,
}

pub struct FxSetAura;

impl HostContract for FxSetAura {
    const NAME: &'static str = "fx.setAura";

    fn schema() -> Schema {
        FxSetAuraInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FxSetAura {
    type Input = FxSetAuraInput;
    type Output = FxSetAuraOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let effect_id = match resolve_effect_id(input.effect_id, input.preset.as_deref()) {
            Ok(effect_id) => effect_id,
            Err(reason) => {
                return Ok(FxSetAuraOutput {
                    accepted: false,
                    effect_id: input.effect_id.unwrap_or_default(),
                    target: input.target.unwrap_or_else(|| "all".to_string()),
                    installed: None,
                    reason: Some(reason),
                });
            }
        };
        let target = match parse_target(input.target.as_deref()) {
            Ok(target) => target,
            Err(reason) => {
                return Ok(FxSetAuraOutput {
                    accepted: false,
                    effect_id,
                    target: input.target.unwrap_or_else(|| "all".to_string()),
                    installed: None,
                    reason: Some(reason),
                });
            }
        };
        let mut plan = FxAuraPlan {
            effect_id,
            target,
            force_effect_id: input.force.unwrap_or(true),
            required_character_ids: input.required_character_ids.unwrap_or_default(),
            ..FxAuraPlan::default()
        };
        if let Some(timing) = input.timing {
            if let Some(speed) = timing.speed {
                plan.animation_speed = speed;
            }
            if let Some(loop_start) = timing.loop_start {
                plan.loop_start = loop_start;
            }
            if let Some(loop_end) = timing.loop_end {
                plan.loop_end = loop_end;
            }
        }
        let report = match fx::set_aura(plan.clone()) {
            Ok(report) => report,
            Err(reason) => {
                return Ok(FxSetAuraOutput {
                    accepted: false,
                    effect_id,
                    target: target.as_str().to_string(),
                    installed: None,
                    reason: Some(reason),
                });
            }
        };
        Ok(FxSetAuraOutput {
            accepted: true,
            effect_id: plan.effect_id,
            target: target.as_str().to_string(),
            installed: report.installed,
            reason: None,
        })
    }
}
#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxDisableAuraInput {}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxDisableAuraOutput {
    pub accepted: bool,
    pub installed: Option<bool>,
    pub reason: Option<String>,
}

pub struct FxDisableAura;

impl HostContract for FxDisableAura {
    const NAME: &'static str = "fx.disableAura";

    fn schema() -> Schema {
        FxDisableAuraInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FxDisableAura {
    type Input = FxDisableAuraInput;
    type Output = FxDisableAuraOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        match fx::disable_aura() {
            Ok(report) => Ok(FxDisableAuraOutput {
                accepted: true,
                installed: report.installed,
                reason: None,
            }),
            Err(reason) => Ok(FxDisableAuraOutput {
                accepted: false,
                installed: None,
                reason: Some(reason),
            }),
        }
    }
}

fn resolve_effect_id(effect_id: Option<u32>, preset: Option<&str>) -> Result<u32, String> {
    if let Some(effect_id) = effect_id {
        return Ok(effect_id);
    }

    match preset.unwrap_or("defaultAura") {
        "greenGura" | "whitebeardAura" | "defaultAura" => Ok(2830),
        other => Err(format!("unknown fx preset: {other}")),
    }
}

fn parse_target(target: Option<&str>) -> Result<FxTarget, String> {
    match target.unwrap_or("all") {
        "all" => Ok(FxTarget::All),
        "localPlayer" => Ok(FxTarget::LocalPlayer),
        other => Err(format!("unknown fx target: {other}")),
    }
}
