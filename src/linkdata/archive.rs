use flate2::read::ZlibDecoder;
use std::collections::{BTreeMap, HashMap};

use crate::limits::{MAX_LINKDATA_ARCHIVE_BYTES, read_to_end_limited};

pub const LINKDATA_MAGIC: u32 = 0x0007_7df9;
const LINKDATA_TABLE_OFFSET: usize = 0x10;
const LINKDATA_RECORD_SIZE: usize = 0x10;
const LINKDATA_OFFSET_GRANULARITY: usize = 0x100;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkDataFile {
    A = 0,
}

impl LinkDataFile {
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::A => "LINKDATA_A.BIN",
        }
    }

    pub const fn relative_path(self) -> &'static str {
        match self {
            Self::A => "LINKDATA/CMN/LINKDATA_A.BIN",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LinkDataEntryId(pub u32);

impl LinkDataEntryId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDataEntry {
    id: LinkDataEntryId,
    table_offset: usize,
    data_offset: usize,
    field_04: u32,
    compressed_span: usize,
    uncompressed_size: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkDataArchive {
    bytes: Vec<u8>,
    entries: Vec<LinkDataEntry>,
    entry_indexes: HashMap<LinkDataEntryId, usize>,
}

impl LinkDataArchive {
    pub fn parse(bytes: impl Into<Vec<u8>>) -> Result<Self, LinkDataError> {
        let bytes = bytes.into();
        if bytes.len() > MAX_LINKDATA_ARCHIVE_BYTES {
            return Err(LinkDataError::ResourceLimitExceeded {
                operation: "parse",
                size: bytes.len(),
            });
        }
        let entries = parse_entries(&bytes)?;
        let entry_indexes = entries
            .iter()
            .enumerate()
            .map(|(index, entry)| (entry.id, index))
            .collect();
        Ok(Self {
            bytes,
            entries,
            entry_indexes,
        })
    }

    pub fn rebuild_with_entry_payloads(
        &self,
        edits: &BTreeMap<LinkDataEntryId, Vec<u8>>,
    ) -> Result<Vec<u8>, LinkDataError> {
        let mut output = rebuild_header(&self.bytes, self.entries.len());
        for entry in &self.entries {
            let payload = self.entry_payload(entry, edits)?;
            align_output(&mut output);
            write_entry_record(&mut output, entry, payload.len());
            output.extend_from_slice(&payload);
        }
        if output.len() > MAX_LINKDATA_ARCHIVE_BYTES {
            return Err(LinkDataError::ResourceLimitExceeded {
                operation: "rebuild",
                size: output.len(),
            });
        }
        Ok(output)
    }

    fn entry_payload(
        &self,
        entry: &LinkDataEntry,
        edits: &BTreeMap<LinkDataEntryId, Vec<u8>>,
    ) -> Result<Vec<u8>, LinkDataError> {
        edits
            .get(&entry.id)
            .cloned()
            .map(Ok)
            .unwrap_or_else(|| inflate_entry(&self.bytes, entry))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LinkDataError {
    InvalidHeader,
    TruncatedTable {
        entry: usize,
    },
    OutOfBounds {
        entry: u32,
    },
    TruncatedChunk {
        entry: u32,
    },
    InflateFailed {
        entry: u32,
        message: String,
    },
    ReadOutOfBounds {
        offset: usize,
    },
    ResourceLimitExceeded {
        operation: &'static str,
        size: usize,
    },
}

impl std::fmt::Display for LinkDataError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidHeader => formatter.write_str("invalid LINKDATA header"),
            Self::TruncatedTable { entry } => {
                write!(formatter, "truncated LINKDATA table at entry {entry}")
            }
            Self::OutOfBounds { entry } => {
                write!(formatter, "LINKDATA entry {entry} out of bounds")
            }
            Self::TruncatedChunk { entry } => {
                write!(formatter, "LINKDATA entry {entry} has a truncated chunk")
            }
            Self::InflateFailed { entry, message } => {
                write!(
                    formatter,
                    "LINKDATA entry {entry} inflate failed: {message}"
                )
            }
            Self::ReadOutOfBounds { offset } => {
                write!(formatter, "LINKDATA read out of bounds at 0x{offset:x}")
            }
            Self::ResourceLimitExceeded { operation, size } => write!(
                formatter,
                "LINKDATA {operation} exceeds {} bytes: {size}",
                MAX_LINKDATA_ARCHIVE_BYTES
            ),
        }
    }
}

impl std::error::Error for LinkDataError {}

fn parse_entries(bytes: &[u8]) -> Result<Vec<LinkDataEntry>, LinkDataError> {
    validate_header(bytes)?;
    let count = read_u32(bytes, 4)? as usize;
    let mut entries = Vec::with_capacity(count);
    for index in 0..count {
        entries.push(parse_entry(bytes, index)?);
    }
    Ok(entries)
}

fn validate_header(bytes: &[u8]) -> Result<(), LinkDataError> {
    if bytes.len() < LINKDATA_TABLE_OFFSET || read_u32(bytes, 0)? != LINKDATA_MAGIC {
        return Err(LinkDataError::InvalidHeader);
    }
    Ok(())
}

fn parse_entry(bytes: &[u8], index: usize) -> Result<LinkDataEntry, LinkDataError> {
    let table_offset = LINKDATA_TABLE_OFFSET + index * LINKDATA_RECORD_SIZE;
    if table_offset + LINKDATA_RECORD_SIZE > bytes.len() {
        return Err(LinkDataError::TruncatedTable { entry: index });
    }
    Ok(LinkDataEntry {
        id: LinkDataEntryId(index as u32),
        table_offset,
        data_offset: read_u32(bytes, table_offset)? as usize * LINKDATA_OFFSET_GRANULARITY,
        field_04: read_u32(bytes, table_offset + 0x04)?,
        compressed_span: read_u32(bytes, table_offset + 0x08)? as usize,
        uncompressed_size: read_u32(bytes, table_offset + 0x0c)? as usize,
    })
}

fn inflate_entry(bytes: &[u8], entry: &LinkDataEntry) -> Result<Vec<u8>, LinkDataError> {
    if entry.uncompressed_size == 0 {
        return raw_entry_payload(bytes, entry);
    }
    inflate_compressed_entry(bytes, entry)
}

fn raw_entry_payload(bytes: &[u8], entry: &LinkDataEntry) -> Result<Vec<u8>, LinkDataError> {
    let end = entry.data_offset + entry.compressed_span;
    bytes
        .get(entry.data_offset..end)
        .map(|payload| payload.to_vec())
        .ok_or(LinkDataError::OutOfBounds {
            entry: entry.id.get(),
        })
}

fn inflate_compressed_entry(bytes: &[u8], entry: &LinkDataEntry) -> Result<Vec<u8>, LinkDataError> {
    let declared = entry.uncompressed_size;
    let block_uncompressed = read_u32(bytes, entry.data_offset)? as usize;
    let expected = declared.min(block_uncompressed);
    let mut cursor = entry.data_offset + 4;
    let mut output = Vec::with_capacity(expected);
    while output.len() < expected {
        let compressed_size = read_u32(bytes, cursor)? as usize;
        cursor += 4;
        cursor = inflate_chunk(bytes, entry, cursor, compressed_size, &mut output)?;
    }
    Ok(output)
}

fn inflate_chunk(
    bytes: &[u8],
    entry: &LinkDataEntry,
    cursor: usize,
    compressed_size: usize,
    output: &mut Vec<u8>,
) -> Result<usize, LinkDataError> {
    let end = cursor + compressed_size;
    let chunk = bytes
        .get(cursor..end)
        .ok_or(LinkDataError::TruncatedChunk {
            entry: entry.id.get(),
        })?;
    let mut decoder = ZlibDecoder::new(chunk);
    let remaining = MAX_LINKDATA_ARCHIVE_BYTES.saturating_sub(output.len()) as u64;
    let inflated = read_to_end_limited(&mut decoder, remaining, "LINKDATA inflated chunk")
        .map_err(|error| LinkDataError::InflateFailed {
            entry: entry.id.get(),
            message: error.to_string(),
        })?;
    output.extend_from_slice(&inflated);
    Ok(end)
}

fn rebuild_header(source: &[u8], entry_count: usize) -> Vec<u8> {
    let table_end = LINKDATA_TABLE_OFFSET + entry_count * LINKDATA_RECORD_SIZE;
    let data_start = align_up(table_end, LINKDATA_OFFSET_GRANULARITY);
    let mut output = vec![0u8; data_start];
    output[..LINKDATA_TABLE_OFFSET].copy_from_slice(&source[..LINKDATA_TABLE_OFFSET]);
    output
}

fn align_output(output: &mut Vec<u8>) {
    while !output.len().is_multiple_of(LINKDATA_OFFSET_GRANULARITY) {
        output.push(0);
    }
}

fn write_entry_record(output: &mut [u8], entry: &LinkDataEntry, payload_len: usize) {
    let offset_units = output.len() / LINKDATA_OFFSET_GRANULARITY;
    write_u32(output, entry.table_offset, offset_units as u32);
    write_u32(output, entry.table_offset + 0x04, entry.field_04);
    write_u32(output, entry.table_offset + 0x08, payload_len as u32);
    write_u32(output, entry.table_offset + 0x0c, 0);
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, LinkDataError> {
    let Some(raw) = bytes.get(offset..offset + 4) else {
        return Err(LinkDataError::ReadOutOfBounds { offset });
    };
    Ok(u32::from_le_bytes(
        raw.try_into()
            .map_err(|_| LinkDataError::ReadOutOfBounds { offset })?,
    ))
}

fn write_u32(bytes: &mut [u8], offset: usize, value: u32) {
    bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
}

fn align_up(value: usize, align: usize) -> usize {
    (value + align - 1) & !(align - 1)
}
