#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Rel32Patch {
    instruction_offset: usize,
    immediate_offset: usize,
    instruction_len: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Disp32Patch {
    offset: usize,
}

impl From<usize> for Disp32Patch {
    fn from(offset: usize) -> Self {
        Self { offset }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum AbsoluteJumpMode {
    ClobberRax,
    PreserveRax,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Condition {
    Zero,
    NotZero,
    BelowOrEqual,
}

pub(crate) fn emit_absolute_jump(code: &mut Vec<u8>, target: usize, mode: AbsoluteJumpMode) {
    match mode {
        AbsoluteJumpMode::ClobberRax => {
            code.extend_from_slice(&[0x48, 0xb8]);
            code.extend_from_slice(&(target as u64).to_le_bytes());
            code.extend_from_slice(&[0xff, 0xe0]);
        }
        AbsoluteJumpMode::PreserveRax => {
            code.push(0x50);
            code.extend_from_slice(&[0x48, 0xb8]);
            code.extend_from_slice(&(target as u64).to_le_bytes());
            code.extend_from_slice(&[0x48, 0x87, 0x04, 0x24, 0xc3]);
        }
    }
}

pub(crate) fn emit_jump(code: &mut Vec<u8>) -> Rel32Patch {
    let instruction_offset = code.len();
    code.push(0xe9);
    let immediate_offset = code.len();
    code.extend_from_slice(&0i32.to_le_bytes());
    Rel32Patch {
        instruction_offset,
        immediate_offset,
        instruction_len: 5,
    }
}

pub(crate) fn emit_conditional_jump(code: &mut Vec<u8>, condition: Condition) -> Rel32Patch {
    let instruction_offset = code.len();
    code.extend_from_slice(match condition {
        Condition::Zero => &[0x0f, 0x84],
        Condition::NotZero => &[0x0f, 0x85],
        Condition::BelowOrEqual => &[0x0f, 0x86],
    });
    let immediate_offset = code.len();
    code.extend_from_slice(&0i32.to_le_bytes());
    Rel32Patch {
        instruction_offset,
        immediate_offset,
        instruction_len: 6,
    }
}

pub(crate) fn emit_cmp_rip_u32(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0x83, 0x3d]);
    let patch = emit_disp32_placeholder(code);
    code.push(0x00);
    patch
}

pub(crate) fn emit_inc_rip_u32(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0xff, 0x05]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_cmp_edx_rip(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0x3b, 0x15]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_movss_xmm2_rip(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0xf3, 0x0f, 0x10, 0x15]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_movss_xmm0_rip(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0xf3, 0x0f, 0x10, 0x05]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_movss_rip_xmm2(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0xf3, 0x0f, 0x11, 0x15]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_movss_rip_xmm0(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0xf3, 0x0f, 0x11, 0x05]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_mulss_xmm1_rip(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0xf3, 0x0f, 0x59, 0x0d]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_mov_eax_rip(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0x8b, 0x05]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_mov_r9d_rip(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0x44, 0x8b, 0x0d]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_mov_rip_ecx(code: &mut Vec<u8>) -> Disp32Patch {
    code.extend_from_slice(&[0x89, 0x0d]);
    emit_disp32_placeholder(code)
}

pub(crate) fn emit_mov_dword_rdi_disp_f32(code: &mut Vec<u8>, disp: u32, value: f32) {
    code.extend_from_slice(&[0xc7, 0x87]);
    code.extend_from_slice(&disp.to_le_bytes());
    code.extend_from_slice(&value.to_bits().to_le_bytes());
}

pub(crate) fn patch_disp32_vec<P>(
    code: &mut [u8],
    base: usize,
    patch: P,
    target: usize,
) -> Result<(), String>
where
    P: Into<Disp32Patch>,
{
    let patch = patch.into();
    let instruction_end = base
        .checked_add(patch.offset)
        .and_then(|value| value.checked_add(4))
        .ok_or_else(|| "rip instruction address overflow".to_string())?;
    let disp = checked_i32_delta(target, instruction_end, "rip displacement")?;
    write_i32(code, patch.offset, disp)
}

pub(crate) fn patch_rel32_vec(
    code: &mut [u8],
    base: usize,
    patch: Rel32Patch,
    target: usize,
) -> Result<(), String> {
    let source = base
        .checked_add(patch.instruction_offset)
        .ok_or_else(|| "jump instruction address overflow".to_string())?;
    let rel = rel32(source, patch.instruction_len, target)?;
    write_i32(code, patch.immediate_offset, rel)
}

pub(crate) fn write_rel32_jump(
    code: &mut [u8],
    source: usize,
    instruction_len: usize,
    target: usize,
) -> Result<(), String> {
    if code.len() < instruction_len || instruction_len < 5 {
        return Err(format!("jump patch too small len=0x{:x}", code.len()));
    }
    let rel = rel32(source, instruction_len, target)?;
    code.fill(0x90);
    code[0] = 0xe9;
    code[1..5].copy_from_slice(&rel.to_le_bytes());
    Ok(())
}

fn rel32(source: usize, instruction_len: usize, target: usize) -> Result<i32, String> {
    let instruction_end = source
        .checked_add(instruction_len)
        .ok_or_else(|| "jump instruction end overflow".to_string())?;
    checked_i32_delta(target, instruction_end, "jump target out of range")
}

fn checked_i32_delta(target: usize, source_end: usize, label: &str) -> Result<i32, String> {
    let delta = target as i128 - source_end as i128;
    i32::try_from(delta).map_err(|_| format!("{label}: value out of i32 range: {delta}"))
}

fn write_i32(code: &mut [u8], offset: usize, value: i32) -> Result<(), String> {
    let end = offset
        .checked_add(4)
        .ok_or_else(|| "i32 patch offset overflow".to_string())?;
    let Some(slot) = code.get_mut(offset..end) else {
        return Err(format!(
            "i32 patch out of range offset=0x{offset:x} len=0x{:x}",
            code.len()
        ));
    };
    slot.copy_from_slice(&value.to_le_bytes());
    Ok(())
}

fn emit_disp32_placeholder(code: &mut Vec<u8>) -> Disp32Patch {
    let offset = code.len();
    code.extend_from_slice(&0i32.to_le_bytes());
    Disp32Patch { offset }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_jump_can_preserve_rax() {
        let mut code = Vec::new();
        emit_absolute_jump(
            &mut code,
            0x1122_3344_5566_7788,
            AbsoluteJumpMode::PreserveRax,
        );

        assert_eq!(code[0], 0x50);
        assert_eq!(&code[1..3], &[0x48, 0xb8]);
        assert_eq!(&code[11..], &[0x48, 0x87, 0x04, 0x24, 0xc3]);
    }
}
