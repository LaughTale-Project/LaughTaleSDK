use std::fmt;
use std::fs::File;
use std::io::{Read, Seek};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub trait ReadSeek: Read + Seek {}

impl<T> ReadSeek for T where T: Read + Seek {}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ReplacementSource {
    path: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModAsset {
    pub file_name: String,
    pub source: ReplacementSource,
}

impl ReplacementSource {
    pub fn file(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn backing_path(&self) -> &Path {
        &self.path
    }

    pub fn payload_size(&self) -> std::io::Result<u64> {
        std::fs::metadata(&self.path).map(|metadata| metadata.len())
    }

    pub fn modified_time(&self) -> Option<SystemTime> {
        std::fs::metadata(&self.path)
            .ok()
            .and_then(|metadata| metadata.modified().ok())
    }

    pub fn open_reader(&self) -> std::io::Result<Box<dyn ReadSeek + Send>> {
        Ok(Box::new(File::open(&self.path)?))
    }
}

impl fmt::Display for ReplacementSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.path.display().fmt(formatter)
    }
}
