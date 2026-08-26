use crate::overlay::{self, OverlayAction, OverlayTab};
use ltsdk_macros::nightly;
use rustts::{
    HostCallback, HostContract, HostContractKind, HostFunction, Schema, TsSchema, VmError,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverlayRegisterTabInput {
    pub owner: String,
    pub tab: OverlayTab,
}

#[derive(Debug, Serialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverlayMutationOutput {
    pub accepted: bool,
    pub reason: Option<String>,
}

#[nightly(feature = "overlay")]
pub struct OverlayRegisterTab;

impl HostContract for OverlayRegisterTab {
    const NAME: &'static str = "overlay.registerTab";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["overlay", "registerTab"];

    fn schema() -> Schema {
        OverlayRegisterTabInput::schema()
    }
    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for OverlayRegisterTab {
    type Input = OverlayRegisterTabInput;
    type Output = OverlayMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        match overlay::register_tab(input.owner, input.tab) {
            Ok(()) => Ok(OverlayMutationOutput {
                accepted: true,
                reason: None,
            }),
            Err(reason) => Ok(OverlayMutationOutput {
                accepted: false,
                reason: Some(reason),
            }),
        }
    }
}

#[derive(Debug, Deserialize, TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverlayUnregisterTabInput {
    pub owner: String,
    pub tab_id: String,
}

#[nightly(feature = "overlay")]
pub struct OverlayUnregisterTab;

impl HostContract for OverlayUnregisterTab {
    const NAME: &'static str = "overlay.unregisterTab";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["overlay", "unregisterTab"];

    fn schema() -> Schema {
        OverlayUnregisterTabInput::schema()
    }
    fn kind() -> HostContractKind {
        HostContractKind::Function
    }
}

impl HostFunction for OverlayUnregisterTab {
    type Input = OverlayUnregisterTabInput;
    type Output = OverlayMutationOutput;

    fn call(input: Self::Input) -> Result<Self::Output, VmError> {
        let removed = overlay::unregister_tab(&input.owner, &input.tab_id);
        Ok(OverlayMutationOutput {
            accepted: removed,
            reason: (!removed).then(|| "tab was not registered".to_string()),
        })
    }
}

#[nightly(feature = "overlay")]
pub struct OverlayActionEvent;

impl HostContract for OverlayActionEvent {
    const NAME: &'static str = "overlay.action";
    const IMPORT_MODULE: &'static str = "oppw4";
    const EXPORT_PATH: &'static [&'static str] = &["overlay", "onAction"];

    fn schema() -> Schema {
        OverlayAction::schema()
    }
    fn kind() -> HostContractKind {
        HostContractKind::Callback
    }
}

impl HostCallback for OverlayActionEvent {
    type Payload = OverlayAction;
}
