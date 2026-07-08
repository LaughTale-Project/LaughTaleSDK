use std::fmt;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

pub trait ReadSeek: Read + Seek {}

impl<T> ReadSeek for T where T: Read + Seek {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReplacementSource {
    File(PathBuf),
    Memory { label: String, bytes: Arc<[u8]> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModAsset {
    pub file_name: String,
    pub source: ReplacementSource,
}

impl ReplacementSource {
    pub fn file(path: PathBuf) -> Self {
        Self::File(path)
    }

    pub fn memory(label: impl Into<String>, bytes: Vec<u8>) -> Self {
        Self::Memory {
            label: label.into(),
            bytes: Arc::<[u8]>::from(bytes),
        }
    }

    pub fn payload_size(&self) -> std::io::Result<u64> {
        match self {
            Self::File(path) => std::fs::metadata(path).map(|metadata| metadata.len()),
            Self::Memory { bytes, .. } => Ok(bytes.len() as u64),
        }
    }

    pub fn modified_time(&self) -> Option<SystemTime> {
        match self {
            Self::File(path) => std::fs::metadata(path)
                .ok()
                .and_then(|metadata| metadata.modified().ok()),
            Self::Memory { .. } => None,
        }
    }

    pub fn open_reader(&self) -> std::io::Result<Box<dyn ReadSeek + Send>> {
        match self {
            Self::File(path) => Ok(Box::new(File::open(path)?)),
            Self::Memory { bytes, .. } => Ok(Box::new(SharedMemoryReader::new(bytes.clone()))),
        }
    }
}

#[derive(Debug, Clone)]
struct SharedMemoryReader {
    bytes: Arc<[u8]>,
    position: u64,
}

impl SharedMemoryReader {
    fn new(bytes: Arc<[u8]>) -> Self {
        Self { bytes, position: 0 }
    }
}

impl Read for SharedMemoryReader {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let start = self.position.min(self.bytes.len() as u64) as usize;
        let available = &self.bytes[start..];
        let count = buffer.len().min(available.len());
        buffer[..count].copy_from_slice(&available[..count]);
        self.position += count as u64;
        Ok(count)
    }
}

impl Seek for SharedMemoryReader {
    fn seek(&mut self, position: SeekFrom) -> std::io::Result<u64> {
        let next = match position {
            SeekFrom::Start(position) => position,
            SeekFrom::Current(offset) => add_signed_offset(self.position, offset)?,
            SeekFrom::End(offset) => add_signed_offset(self.bytes.len() as u64, offset)?,
        };
        self.position = next;
        Ok(self.position)
    }
}

fn add_signed_offset(base: u64, offset: i64) -> std::io::Result<u64> {
    if offset >= 0 {
        return base
            .checked_add(offset as u64)
            .ok_or_else(invalid_seek_position);
    }
    base.checked_sub(offset.unsigned_abs())
        .ok_or_else(invalid_seek_position)
}

fn invalid_seek_position() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::InvalidInput,
        "invalid memory payload seek",
    )
}
impl fmt::Display for ReplacementSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => path.display().fmt(formatter),
            Self::Memory { label, .. } => formatter.write_str(label),
        }
    }
}
