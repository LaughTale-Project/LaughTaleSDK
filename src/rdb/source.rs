use std::fmt;
use std::fs::File;
use std::io::{Cursor, Read, Seek};
use std::path::PathBuf;
use std::time::SystemTime;

pub trait ReadSeek: Read + Seek {}

impl<T> ReadSeek for T where T: Read + Seek {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ReplacementSource {
    File(PathBuf),
    Memory { label: String, bytes: Vec<u8> },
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
            bytes,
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
            Self::Memory { bytes, .. } => Ok(Box::new(Cursor::new(bytes.clone()))),
        }
    }
}

impl fmt::Display for ReplacementSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => path.display().fmt(formatter),
            Self::Memory { label, .. } => formatter.write_str(label),
        }
    }
}
