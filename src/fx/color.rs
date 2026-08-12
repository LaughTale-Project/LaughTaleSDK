use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{OnceLock, RwLock};

use crate::diagnostics;

use super::memory;

const EFFECT_HEADER_BYTES: usize = 0x18;
const PARAMETER_RECORD_BYTES: usize = 0x34;
const PARAMETER_POINTER_OFFSET: usize = 0x10;
const RGBA_OFFSET: usize = 0x14;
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
    Validated,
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
    Ok(validated_report(false))
}

pub(super) fn clear_request() -> ColorApplyReport {
    let mut guard = request_state()
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    *guard = None;
    validated_report(false)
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

const fn validated_report(applied: bool) -> ColorApplyReport {
    ColorApplyReport {
        layout: ColorLayoutStatus::Validated,
        applied,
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

pub(super) const fn rgba_address(
    layout: ColorLayoutStatus,
    parameter_base: usize,
) -> Option<usize> {
    match layout {
        ColorLayoutStatus::Unvalidated => None,
        ColorLayoutStatus::Validated => parameter_base.checked_add(RGBA_OFFSET),
    }
}

fn validated_rgba_address(effect: &[u8], params: &[u8]) -> Option<usize> {
    if effect.len() < EFFECT_HEADER_BYTES || params.len() < PARAMETER_RECORD_BYTES {
        return None;
    }
    let effect_id = u32::from_le_bytes(effect[0..4].try_into().ok()?);
    let parameter_base = u64::from_le_bytes(
        effect[PARAMETER_POINTER_OFFSET..PARAMETER_POINTER_OFFSET + 8]
            .try_into()
            .ok()?,
    ) as usize;
    let parameter_effect_id = u32::from_le_bytes(params[0..4].try_into().ok()?);
    let record_tail = u32::from_le_bytes(params[0x30..0x34].try_into().ok()?);
    let rgba_is_finite = (0..4).all(|channel| {
        let offset = RGBA_OFFSET + channel * size_of::<f32>();
        f32::from_le_bytes(params[offset..offset + 4].try_into().expect("RGBA slice")).is_finite()
    });

    (effect_id != 0
        && effect_id == parameter_effect_id
        && parameter_base >= 0x1_0000
        && record_tail == u32::MAX
        && rgba_is_finite)
        .then(|| rgba_address(ColorLayoutStatus::Validated, parameter_base))
        .flatten()
}

pub(super) fn apply_match(effect_base: usize, request: RgbaRequest) {
    if effect_base == 0 {
        return;
    }
    let count = OBSERVATION_COUNT.fetch_add(1, Ordering::Relaxed) + 1;
    let mut effect = [0_u8; EFFECT_HEADER_BYTES];
    let result = memory::read(effect_base, &mut effect).and_then(|()| {
        let parameter_base = u64::from_le_bytes(
            effect[PARAMETER_POINTER_OFFSET..PARAMETER_POINTER_OFFSET + 8]
                .try_into()
                .expect("parameter pointer slice"),
        ) as usize;
        let mut params = [0_u8; PARAMETER_RECORD_BYTES];
        memory::read(parameter_base, &mut params)?;
        let rgba_address = validated_rgba_address(&effect, &params).ok_or_else(|| {
            "effect parameter record did not match the validated layout".to_string()
        })?;
        let mut rgba = [0_u8; 16];
        for (index, channel) in [
            request.color.r,
            request.color.g,
            request.color.b,
            request.color.a,
        ]
        .into_iter()
        .enumerate()
        {
            rgba[index * 4..index * 4 + 4].copy_from_slice(&channel.to_le_bytes());
        }
        memory::write(rgba_address, &rgba)?;
        let mut readback = [0_u8; 16];
        memory::read(rgba_address, &mut readback)?;
        (readback == rgba)
            .then_some(())
            .ok_or_else(|| "RGBA readback differed after write".to_string())
    });

    if !ObservationThrottle.should_log(count) {
        return;
    }
    match result {
        Ok(()) => diagnostics::info(
            "fx_rgba",
            format!(
                "applied effect_id={} observation={} layout=validated rgba={:.3},{:.3},{:.3},{:.3}",
                request.effect_id,
                count,
                request.color.r,
                request.color.g,
                request.color.b,
                request.color.a
            ),
        ),
        Err(reason) => diagnostics::warn(
            "fx_rgba",
            format!(
                "matched effect_id={} observation={} layout=unvalidated apply_error={reason}",
                request.effect_id, count
            ),
        ),
    }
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
        assert_eq!(report.layout, ColorLayoutStatus::Validated);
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
    fn validated_layout_resolves_rgba_inside_the_effect_parameter_record() {
        let mut effect = [0_u8; 0x18];
        effect[0..4].copy_from_slice(&0x497d2_u32.to_le_bytes());
        effect[4..8].copy_from_slice(&u32::MAX.to_le_bytes());
        effect[0x10..0x18].copy_from_slice(&0x2_0000_usize.to_le_bytes());

        let mut params = [0_u8; 0x34];
        params[0..4].copy_from_slice(&0x497d2_u32.to_le_bytes());
        params[0x14..0x18].copy_from_slice(&1.0_f32.to_le_bytes());
        params[0x18..0x1c].copy_from_slice(&1.0_f32.to_le_bytes());
        params[0x1c..0x20].copy_from_slice(&1.0_f32.to_le_bytes());
        params[0x20..0x24].copy_from_slice(&1.0_f32.to_le_bytes());
        params[0x30..0x34].copy_from_slice(&u32::MAX.to_le_bytes());

        assert_eq!(validated_rgba_address(&effect, &params), Some(0x2_0014));
    }

    #[test]
    fn layout_validation_rejects_a_parameter_record_from_another_effect() {
        let mut effect = [0_u8; 0x18];
        effect[0..4].copy_from_slice(&7_u32.to_le_bytes());
        effect[4..8].copy_from_slice(&7_u32.to_le_bytes());
        effect[0x10..0x18].copy_from_slice(&0x2_0000_usize.to_le_bytes());

        let mut params = [0_u8; 0x34];
        params[0..4].copy_from_slice(&8_u32.to_le_bytes());
        params[0x30..0x34].copy_from_slice(&u32::MAX.to_le_bytes());

        assert_eq!(validated_rgba_address(&effect, &params), None);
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
