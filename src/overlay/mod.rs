//! Thread-safe retained UI model shared by TypeScript mods and the renderer.

mod backend;

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, RwLock};

pub const DEBUG_OWNER: &str = "ltsdk";
pub const DEBUG_TAB_ID: &str = "debug";
const MAX_TABS: usize = 64;
const MAX_WIDGETS_PER_TAB: usize = 256;
const MAX_TEXT_BYTES: usize = 4 * 1024;
const MAX_PENDING_ACTIONS: usize = 256;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverlayTab {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub widgets: Vec<OverlayWidget>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverlayWidget {
    /// `heading`, `text`, `keyValue`, `separator`, `progress`, `button`, `number`,
    /// `slider` or `checkbox`.
    pub kind: String,
    pub id: Option<String>,
    pub label: Option<String>,
    pub value: Option<String>,
    pub progress: Option<f32>,
    pub number_value: Option<f64>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub checked: Option<bool>,
}

impl OverlayWidget {
    pub fn key_value(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            kind: "keyValue".to_string(),
            id: None,
            label: Some(label.into()),
            value: Some(value.into()),
            progress: None,
            number_value: None,
            min: None,
            max: None,
            step: None,
            checked: None,
        }
    }

    pub fn heading(label: impl Into<String>) -> Self {
        Self {
            kind: "heading".to_string(),
            id: None,
            label: Some(label.into()),
            value: None,
            progress: None,
            number_value: None,
            min: None,
            max: None,
            step: None,
            checked: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, rustts::TsSchema)]
#[serde(rename_all = "camelCase")]
pub struct OverlayAction {
    pub owner: String,
    pub tab_id: String,
    pub widget_id: String,
    pub number_value: Option<f64>,
    pub checked: Option<bool>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RegisteredTab {
    pub owner: String,
    pub tab: OverlayTab,
}

static TABS: OnceLock<RwLock<BTreeMap<(String, String), OverlayTab>>> = OnceLock::new();
static ACTIONS: OnceLock<Mutex<VecDeque<OverlayAction>>> = OnceLock::new();
static DEBUG_ENABLED: AtomicBool = AtomicBool::new(false);

fn tabs() -> &'static RwLock<BTreeMap<(String, String), OverlayTab>> {
    TABS.get_or_init(|| RwLock::new(BTreeMap::new()))
}

fn actions() -> &'static Mutex<VecDeque<OverlayAction>> {
    ACTIONS.get_or_init(|| Mutex::new(VecDeque::new()))
}

pub fn register_tab(owner: String, tab: OverlayTab) -> Result<(), String> {
    validate_id(&owner, "owner")?;
    validate_id(&tab.id, "tab id")?;
    validate_text(&tab.title, "tab title")?;
    if tab.widgets.len() > MAX_WIDGETS_PER_TAB {
        return Err(format!(
            "tab has too many widgets (max {MAX_WIDGETS_PER_TAB})"
        ));
    }
    for widget in &tab.widgets {
        validate_widget(widget)?;
    }

    let mut guard = tabs().write().map_err(|_| "overlay registry poisoned")?;
    let key = (owner, tab.id.clone());
    if !guard.contains_key(&key) && guard.len() >= MAX_TABS {
        return Err(format!("overlay has too many tabs (max {MAX_TABS})"));
    }
    guard.insert(key, tab);
    Ok(())
}

pub fn unregister_tab(owner: &str, tab_id: &str) -> bool {
    tabs()
        .write()
        .map(|mut guard| {
            guard
                .remove(&(owner.to_string(), tab_id.to_string()))
                .is_some()
        })
        .unwrap_or(false)
}

#[must_use]
pub fn snapshot() -> Vec<RegisteredTab> {
    tabs()
        .read()
        .map(|guard| {
            guard
                .iter()
                .map(|((owner, _), tab)| RegisteredTab {
                    owner: owner.clone(),
                    tab: tab.clone(),
                })
                .collect()
        })
        .unwrap_or_default()
}

pub fn queue_action(action: OverlayAction) {
    if let Ok(mut guard) = actions().lock() {
        if guard.len() == MAX_PENDING_ACTIONS {
            guard.pop_front();
        }
        guard.push_back(action);
    }
}

pub fn drain_actions() -> Vec<OverlayAction> {
    actions()
        .lock()
        .map(|mut guard| guard.drain(..).collect())
        .unwrap_or_default()
}

pub fn update_debug_tab(frame: u64, runtime_summary: impl Into<String>) {
    if !DEBUG_ENABLED.load(Ordering::Relaxed) {
        return;
    }
    let context = crate::game::context();
    let mission = crate::mission::current();
    let active = crate::game::active_character();
    let mut widgets = vec![
        OverlayWidget::heading("Runtime"),
        OverlayWidget::key_value("frame", frame.to_string()),
        OverlayWidget::key_value("vm", runtime_summary),
        OverlayWidget::key_value(
            "RDB replacements",
            crate::rdb::replacement_count().to_string(),
        ),
        OverlayWidget::key_value(
            "LINKDATA replacements",
            crate::linkdata::replacement_count().to_string(),
        ),
        OverlayWidget::key_value("payload roots", context.payload_roots.len().to_string()),
        OverlayWidget::key_value(
            "payload archives",
            context.payload_archives.len().to_string(),
        ),
        OverlayWidget::heading("Game"),
    ];
    if let Some(mission) = mission {
        widgets.push(OverlayWidget::key_value("mission", mission.id));
        widgets.push(OverlayWidget::key_value(
            "mission runtime id",
            mission.runtime_id.to_string(),
        ));
        widgets.push(OverlayWidget::key_value(
            "difficulty",
            format!("{:?}", mission.difficulty),
        ));
    } else {
        widgets.push(OverlayWidget::key_value("mission", "none"));
    }
    if let Some(active) = active {
        widgets.push(OverlayWidget::key_value(
            "active character runtime id",
            active.runtime_id.to_string(),
        ));
        widgets.push(OverlayWidget::key_value(
            "local player slot",
            active.local_player.to_string(),
        ));
    } else {
        widgets.push(OverlayWidget::key_value("active character", "none"));
    }

    let _ = register_tab(
        DEBUG_OWNER.to_string(),
        OverlayTab {
            id: DEBUG_TAB_ID.to_string(),
            title: "Debug".to_string(),
            widgets,
        },
    );
}

pub fn configure_debug(enabled: bool) {
    DEBUG_ENABLED.store(enabled, Ordering::SeqCst);
    if !enabled {
        unregister_tab(DEBUG_OWNER, DEBUG_TAB_ID);
    }
}

pub fn enable_debug() {
    configure_debug(true);
}

pub fn start_backend() {
    backend::start();
}

fn validate_widget(widget: &OverlayWidget) -> Result<(), String> {
    match widget.kind.as_str() {
        "heading" | "text" | "keyValue" | "separator" | "progress" | "button" | "number"
        | "slider" | "checkbox" => {}
        other => return Err(format!("unknown overlay widget kind: {other}")),
    }
    for (value, label) in [
        (widget.id.as_deref(), "widget id"),
        (widget.label.as_deref(), "widget label"),
        (widget.value.as_deref(), "widget value"),
    ] {
        if let Some(value) = value {
            validate_text(value, label)?;
        }
    }
    if matches!(
        widget.kind.as_str(),
        "button" | "number" | "slider" | "checkbox"
    ) {
        validate_id(
            widget.id.as_deref().unwrap_or_default(),
            "interactive widget id",
        )?;
    }
    if let Some(progress) = widget.progress
        && (!progress.is_finite() || !(0.0..=1.0).contains(&progress))
    {
        return Err("progress must be finite and between 0 and 1".to_string());
    }
    for (value, label) in [
        (widget.number_value, "number value"),
        (widget.min, "minimum"),
        (widget.max, "maximum"),
        (widget.step, "step"),
    ] {
        if value.is_some_and(|value| !value.is_finite()) {
            return Err(format!("{label} must be finite"));
        }
    }
    if widget.step.is_some_and(|step| step <= 0.0) {
        return Err("step must be greater than zero".to_string());
    }
    if widget.kind == "slider" {
        let min = widget.min.ok_or("slider minimum is required")?;
        let max = widget.max.ok_or("slider maximum is required")?;
        if min > max {
            return Err("slider minimum must not exceed maximum".to_string());
        }
    }
    Ok(())
}

fn validate_id(value: &str, label: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > 128
        || !value
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || "-_.".contains(character))
    {
        return Err(format!("invalid {label}: {value}"));
    }
    Ok(())
}

fn validate_text(value: &str, label: &str) -> Result<(), String> {
    if value.len() > MAX_TEXT_BYTES {
        return Err(format!("{label} is too long (max {MAX_TEXT_BYTES} bytes)"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registration_is_namespaced_by_owner() {
        let tab = OverlayTab {
            id: "status".to_string(),
            title: "Status".to_string(),
            widgets: vec![OverlayWidget::key_value("ready", "yes")],
        };
        register_tab("mod-a".to_string(), tab.clone()).unwrap();
        register_tab("mod-b".to_string(), tab).unwrap();

        let snapshot = snapshot();
        assert!(snapshot.iter().any(|tab| tab.owner == "mod-a"));
        assert!(snapshot.iter().any(|tab| tab.owner == "mod-b"));
        unregister_tab("mod-a", "status");
        unregister_tab("mod-b", "status");
    }

    #[test]
    fn rejects_unbounded_or_unknown_widgets() {
        let error = register_tab(
            "mod-a".to_string(),
            OverlayTab {
                id: "bad".to_string(),
                title: "Bad".to_string(),
                widgets: vec![OverlayWidget {
                    kind: "html".to_string(),
                    id: None,
                    label: None,
                    value: None,
                    progress: None,
                    number_value: None,
                    min: None,
                    max: None,
                    step: None,
                    checked: None,
                }],
            },
        )
        .unwrap_err();
        assert!(error.contains("unknown overlay widget kind"));
    }

    #[test]
    fn enabling_builtin_debug_exposes_the_status_tab() {
        enable_debug();
        update_debug_tab(1, "ready");

        assert!(
            snapshot()
                .iter()
                .any(|tab| tab.owner == DEBUG_OWNER && tab.tab.id == DEBUG_TAB_ID)
        );

        configure_debug(false);
    }

    #[test]
    fn interactive_controls_validate_and_preserve_action_values() {
        let owner = "fx-settings";
        let tab_id = "fx";
        register_tab(
            owner.to_string(),
            OverlayTab {
                id: tab_id.to_string(),
                title: "FX".to_string(),
                widgets: vec![
                    OverlayWidget {
                        kind: "number".to_string(),
                        id: Some("effect_id".to_string()),
                        label: Some("Effect ID".to_string()),
                        value: None,
                        progress: None,
                        number_value: Some(2830.0),
                        min: Some(0.0),
                        max: Some(u32::MAX as f64),
                        step: Some(1.0),
                        checked: None,
                    },
                    OverlayWidget {
                        kind: "checkbox".to_string(),
                        id: Some("force".to_string()),
                        label: Some("Force".to_string()),
                        value: None,
                        progress: None,
                        number_value: None,
                        min: None,
                        max: None,
                        step: None,
                        checked: Some(true),
                    },
                ],
            },
        )
        .expect("register interactive tab");
        queue_action(OverlayAction {
            owner: owner.to_string(),
            tab_id: tab_id.to_string(),
            widget_id: "effect_id".to_string(),
            number_value: Some(42.0),
            checked: None,
        });

        assert_eq!(drain_actions()[0].number_value, Some(42.0));
        unregister_tab(owner, tab_id);
    }
}
