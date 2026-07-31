//! Resource limits for untrusted mod packages and assets.

use std::io::Read;

pub const MAX_MOD_ZIP_ENTRIES: usize = 2_048;
pub const MAX_MOD_ZIP_TOTAL_BYTES: u64 = 512 * 1024 * 1024;
pub const MAX_MOD_PAYLOAD_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_LINKDATA_ARCHIVE_BYTES: usize = 512 * 1024 * 1024;

pub fn validate_mod_payload_size(size: u64, label: &str) -> Result<(), String> {
    if size > MAX_MOD_PAYLOAD_BYTES {
        return Err(format!(
            "{label} is too large: {size} bytes exceeds {} bytes",
            MAX_MOD_PAYLOAD_BYTES
        ));
    }
    Ok(())
}

pub fn read_to_end_limited(
    reader: &mut impl Read,
    limit: u64,
    label: &str,
) -> Result<Vec<u8>, std::io::Error> {
    let capacity = usize::try_from(limit.min(1024 * 1024)).unwrap_or(1024 * 1024);
    let mut bytes = Vec::with_capacity(capacity);
    let mut limited = reader.take(limit.saturating_add(1));
    limited.read_to_end(&mut bytes)?;
    if bytes.len() as u64 > limit {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            format!("{label} exceeds {limit} bytes"),
        ));
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::{MAX_MOD_PAYLOAD_BYTES, read_to_end_limited, validate_mod_payload_size};

    #[test]
    fn payload_limit_rejects_oversized_assets() {
        assert!(validate_mod_payload_size(MAX_MOD_PAYLOAD_BYTES, "payload").is_ok());
        assert!(validate_mod_payload_size(MAX_MOD_PAYLOAD_BYTES + 1, "payload").is_err());
    }

    #[test]
    fn limited_reader_rejects_a_stream_larger_than_its_limit() {
        let mut input = Cursor::new([1_u8, 2, 3]);
        assert!(read_to_end_limited(&mut input, 2, "payload").is_err());
    }
}
