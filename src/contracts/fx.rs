use crate::{
    data::find_character,
    diagnostics,
    fx::{self, FxAuraPlan, FxTarget},
};
use ltsdk_macros::nightly;
use rustts::{HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxAuraTimingInput {
    pub speed: Option<f32>,
    pub loop_start: Option<f32>,
    pub loop_end: Option<f32>,
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxEffectInput {
    pub effect_id: u32,
    pub force: Option<bool>,
    pub timing: Option<FxAuraTimingInput>,
}

#[derive(Debug, Deserialize, TsSchema)]
pub struct FxAddInput(pub String, pub FxEffectInput);

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxAddOutput {
    pub accepted: bool,
    pub name: String,
    pub effect_id: u32,
    pub installed: Option<bool>,
    pub reason: Option<String>,
}

#[nightly(feature = "fx")]
pub struct FxAdd;

impl HostContract for FxAdd {
    const NAME: &'static str = "fx.add";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fx", "add"];

    fn schema() -> Schema {
        FxAddInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FxAdd {
    type Input = FxAddInput;
    type Output = FxAddOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let FxAddInput(name, config) = input;
        let effect_id = config.effect_id;
        diagnostics::info(
            "fx",
            format!("fx.add called name={name} effect_id={effect_id}"),
        );
        let mut plan = FxAuraPlan {
            effect_id,
            target: FxTarget::All,
            force_effect_id: config.force.unwrap_or(true),
            required_character_ids: Vec::new(),
            ..FxAuraPlan::default()
        };
        apply_timing(&mut plan, config.timing);
        match fx::add_effect(name.clone(), plan) {
            Ok(report) => Ok(FxAddOutput {
                accepted: true,
                name,
                effect_id,
                installed: report.installed,
                reason: None,
            }),
            Err(reason) => Ok(FxAddOutput {
                accepted: false,
                name,
                effect_id,
                installed: None,
                reason: Some(reason),
            }),
        }
    }
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxClearOutput {
    pub accepted: bool,
    pub name: String,
    pub installed: Option<bool>,
    pub reason: Option<String>,
}

#[nightly(feature = "fx")]
pub struct FxClear;

impl HostContract for FxClear {
    const NAME: &'static str = "fx.clear";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fx", "clear"];

    fn schema() -> Schema {
        String::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FxClear {
    type Input = String;
    type Output = FxClearOutput;

    fn call(name: Self::Input) -> Result<Self::Output, VmError> {
        diagnostics::info("fx", format!("fx.clear called name={name}"));
        match fx::clear_effect(&name) {
            Ok(report) => Ok(FxClearOutput {
                accepted: true,
                name,
                installed: report.installed,
                reason: None,
            }),
            Err(reason) => Ok(FxClearOutput {
                accepted: false,
                name,
                installed: None,
                reason: Some(reason),
            }),
        }
    }
}
#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxSetAuraInput {
    pub effect_id: u32,
    pub target: Option<String>,
    pub force: Option<bool>,
    pub timing: Option<FxAuraTimingInput>,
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

#[nightly(feature = "fx")]
pub struct FxSetAura;

impl HostContract for FxSetAura {
    const NAME: &'static str = "fx.setAura";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fx", "setAura"];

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
        let effect_id = input.effect_id;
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
            target: target.clone(),
            force_effect_id: input.force.unwrap_or(true),
            required_character_ids: required_character_ids(&target),
            ..FxAuraPlan::default()
        };
        apply_timing(&mut plan, input.timing);
        let report = match fx::set_aura(plan.clone()) {
            Ok(report) => report,
            Err(reason) => {
                return Ok(FxSetAuraOutput {
                    accepted: false,
                    effect_id,
                    target: target.label(),
                    installed: None,
                    reason: Some(reason),
                });
            }
        };
        Ok(FxSetAuraOutput {
            accepted: true,
            effect_id: plan.effect_id,
            target: target.label(),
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

#[nightly(feature = "fx")]
pub struct FxDisableAura;

impl HostContract for FxDisableAura {
    const NAME: &'static str = "fx.disableAura";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fx", "disableAura"];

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

fn apply_timing(plan: &mut FxAuraPlan, timing: Option<FxAuraTimingInput>) {
    if let Some(timing) = timing {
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
}

fn parse_target(target: Option<&str>) -> Result<FxTarget, String> {
    let target = target.unwrap_or("all").trim();
    match target {
        "all" => Ok(FxTarget::All),
        "localPlayer" => Ok(FxTarget::LocalPlayer),
        character_id => {
            let character = find_character(character_id)
                .ok_or_else(|| format!("unknown fx target character: {character_id}"))?;
            let runtime_id = character.runtime_id.ok_or_else(|| {
                format!("fx target character has no runtime id: {}", character.id)
            })?;
            let runtime_id = u16::try_from(runtime_id)
                .map_err(|_| format!("fx target runtime id out of range: {runtime_id}"))?;
            Ok(FxTarget::Character {
                id: character.id,
                runtime_id,
            })
        }
    }
}

fn required_character_ids(target: &FxTarget) -> Vec<u16> {
    match target {
        FxTarget::Character { runtime_id, .. } => vec![*runtime_id],
        _ => Vec::new(),
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize, TsSchema)]
pub struct FxRgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl From<fx::RgbaColor> for FxRgbaColor {
    fn from(color: fx::RgbaColor) -> Self {
        Self {
            r: color.r,
            g: color.g,
            b: color.b,
            a: color.a,
        }
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxSetRgbaColorInput {
    pub effect_id: u32,
    pub target: String,
    pub color: FxRgbaColor,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct FxSetRgbaColorOutput {
    pub accepted: bool,
    pub effect_id: u32,
    pub target: String,
    pub color: Option<FxRgbaColor>,
    pub applied: bool,
    pub reason: Option<String>,
}

#[nightly(feature = "fx")]
pub struct FxSetRgbaColor;

impl HostContract for FxSetRgbaColor {
    const NAME: &'static str = "fx.setRGBAColor";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fx", "setRGBAColor"];

    fn schema() -> Schema {
        FxSetRgbaColorInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FxSetRgbaColor {
    type Input = FxSetRgbaColorInput;
    type Output = FxSetRgbaColorOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let effect_id = input.effect_id;
        let target = input.target.trim().to_string();
        let color =
            match fx::RgbaColor::new(input.color.r, input.color.g, input.color.b, input.color.a) {
                Ok(color) => color,
                Err(reason) => {
                    return Ok(FxSetRgbaColorOutput {
                        accepted: false,
                        effect_id,
                        target,
                        color: None,
                        applied: false,
                        reason: Some(reason),
                    });
                }
            };
        if target != "localPlayer" {
            return Ok(FxSetRgbaColorOutput {
                accepted: false,
                effect_id,
                target,
                color: Some(color.into()),
                applied: false,
                reason: Some(
                    "fx.setRGBAColor currently supports only target localPlayer".to_string(),
                ),
            });
        }
        let report = match fx::set_rgba_color(effect_id, color) {
            Ok(report) => report,
            Err(reason) => {
                return Ok(FxSetRgbaColorOutput {
                    accepted: false,
                    effect_id,
                    target,
                    color: Some(color.into()),
                    applied: false,
                    reason: Some(reason),
                });
            }
        };
        Ok(FxSetRgbaColorOutput {
            accepted: report.layout == fx::ColorLayoutStatus::Validated,
            effect_id,
            target,
            color: Some(color.into()),
            applied: report.applied,
            reason: (report.layout == fx::ColorLayoutStatus::Unvalidated)
                .then(|| "FX RGBA layout is not validated for this executable".to_string()),
        })
    }
}

#[derive(Debug, Deserialize, TsSchema)]
pub struct FxClearRgbaColorInput {}

#[derive(Debug, Serialize, TsSchema)]
pub struct FxClearRgbaColorOutput {
    pub accepted: bool,
    pub applied: bool,
    pub reason: Option<String>,
}

#[nightly(feature = "fx")]
pub struct FxClearRgbaColor;

impl HostContract for FxClearRgbaColor {
    const NAME: &'static str = "fx.clearRGBAColor";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["fx", "clearRGBAColor"];

    fn schema() -> Schema {
        FxClearRgbaColorInput::schema()
    }

    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for FxClearRgbaColor {
    type Input = FxClearRgbaColorInput;
    type Output = FxClearRgbaColorOutput;

    fn call(_input: Self::Input) -> Result<Self::Output, VmError> {
        let report = fx::clear_rgba_color();
        Ok(FxClearRgbaColorOutput {
            accepted: true,
            applied: report.applied,
            reason: None,
        })
    }
}
