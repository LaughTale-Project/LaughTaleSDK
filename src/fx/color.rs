use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use crate::diagnostics;

use super::memory;

const OBSERVATION_BYTES: usize = 64;
static OBSERVATION_COUNT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RgbaColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl RgbaColor {
    pub const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    };

    pub fn new(r: f32, g: f32, b: f32, a: f32) -> Result<Self, String> {
        if ![r, g, b, a].into_iter().all(f32::is_finite) {
            return Err("RGBA channels must be finite numbers".to_string());
        }
        Ok(Self {
            r: r.clamp(0.0, 1.0),
            g: g.clamp(0.0, 1.0),
            b: b.clamp(0.0, 1.0),
            a: a.clamp(0.0, 1.0),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct RgbaRequest {
    pub(super) effect_id: u32,
    pub(super) color: RgbaColor,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ColorLayoutStatus {
    Unvalidated,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorApplyReport {
    pub layout: ColorLayoutStatus,
    pub applied: bool,
}

pub(super) struct ObservationThrottle;

impl ObservationThrottle {
    pub(super) const fn should_log(&self, count: u64) -> bool {
        count == 1 || count.is_multiple_of(120)
    }
}

static REQUEST: OnceLock<RwLock<Option<RgbaRequest>>> = OnceLock::new();

pub(super) fn set_request(effect_id: u32, color: RgbaColor) -> Result<ColorApplyReport, String> {
    let mut guard = request_state()
        .write()
        .map_err(|_| "FX RGBA request lock poisoned".to_string())?;
    *guard = Some(RgbaRequest { effect_id, color });
    Ok(unvalidated_report())
}

pub(super) fn clear_request() -> ColorApplyReport {
    let mut guard = request_state()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = None;
    unvalidated_report()
}

pub(super) fn request() -> Option<RgbaRequest> {
    request_state()
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .to_owned()
}

fn request_state() -> &'static RwLock<Option<RgbaRequest>> {
    REQUEST.get_or_init(|| RwLock::new(None))
}

const fn unvalidated_report() -> ColorApplyReport {
    ColorApplyReport {
        layout: ColorLayoutStatus::Unvalidated,
        applied: false,
    }
}

pub(super) fn matches_request(
    request: &RgbaRequest,
    observed_effect_id: u32,
    observed_owner: usize,
    local_player_fx_owner: usize,
) -> bool {
    request.effect_id == observed_effect_id
        && observed_owner != 0
        && observed_owner == local_player_fx_owner
}

pub(super) const fn rgba_address(layout: ColorLayoutStatus, _effect_base: usize) -> Option<usize> {
    match layout {
        ColorLayoutStatus::Unvalidated => None,
    }
}

pub(super) fn observe_match(effect_base: usize, request: RgbaRequest) {
    if effect_base == 0 {
        return;
    }
    let layout = ColorLayoutStatus::Unvalidated;
    if rgba_address(layout, effect_base).is_some() {
        return;
    }
    let count = OBSERVATION_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    if !ObservationThrottle.should_log(count) {
        return;
    }
    let mut snapshot = [0_u8; OBSERVATION_BYTES];
    match memory::read(effect_base, &mut snapshot) {
        Ok(()) => diagnostics::info(
            "fx_rgba",
            format!(
                "matched effect_id={} observation={} layout=unvalidated requested_rgba={:.3},{:.3},{:.3},{:.3} snapshot={}",
                request.effect_id,
                count,
                request.color.r,
                request.color.g,
                request.color.b,
                request.color.a,
                snapshot_hex(&snapshot)
            ),
        ),
        Err(reason) => diagnostics::warn(
            "fx_rgba",
            format!(
                "matched effect_id={} observation={} layout=unvalidated snapshot_error={reason}",
                request.effect_id, count
            ),
        ),
    }
}

fn snapshot_hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_finite_rgba_channels() {
        assert_eq!(
            RgbaColor::new(-1.0, 0.25, 2.0, 1.0).expect("finite RGBA"),
            RgbaColor {
                r: 0.0,
                g: 0.25,
                b: 1.0,
                a: 1.0,
            }
        );
    }

    #[test]
    fn rejects_non_finite_rgba_channels() {
        assert!(RgbaColor::new(f32::NAN, 0.0, 0.0, 1.0).is_err());
        assert!(RgbaColor::new(0.0, f32::INFINITY, 0.0, 1.0).is_err());
    }

    #[test]
    fn request_matches_only_effect_and_local_owner() {
        let request = RgbaRequest {
            effect_id: 2830,
            color: RgbaColor::WHITE,
        };

        assert!(matches_request(&request, 2830, 0x1234, 0x1234));
        assert!(!matches_request(&request, 42, 0x1234, 0x1234));
        assert!(!matches_request(&request, 2830, 0x5678, 0x1234));
        assert!(!matches_request(&request, 2830, 0, 0));
    }

    #[test]
    fn setting_replaces_and_clearing_removes_the_rgba_request() {
        clear_request();
        let first = RgbaColor::new(1.0, 0.0, 0.0, 1.0).expect("red");
        let second = RgbaColor::new(0.0, 0.0, 1.0, 0.5).expect("blue");

        let report = set_request(2830, first).expect("set first request");
        assert_eq!(report.layout, ColorLayoutStatus::Unvalidated);
        assert!(!report.applied);
        assert_eq!(request().expect("first request").color, first);

        set_request(42, second).expect("replace request");
        assert_eq!(request().expect("replacement request").effect_id, 42);
        assert_eq!(request().expect("replacement request").color, second);

        let report = clear_request();
        assert!(!report.applied);
        assert!(request().is_none());
    }

    #[test]
    fn unvalidated_layout_never_returns_a_write_target() {
        assert_eq!(rgba_address(ColorLayoutStatus::Unvalidated, 0x1000), None);
    }

    #[test]
    fn diagnostic_logging_is_throttled() {
        let throttle = ObservationThrottle;

        assert!(throttle.should_log(1));
        assert!(!throttle.should_log(2));
        assert!(throttle.should_log(120));
        assert!(throttle.should_log(240));
    }
}
