use super::{ArchiveScan, RdbBlock, ReplacementSource, VirtualHandleTable, parse_block_tail};
use std::collections::BTreeMap;
use std::io::SeekFrom;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualReplacement {
    pub archive_name: String,
    pub file_name: String,
    pub source: ReplacementSource,
    pub mod_size: Option<u64>,
    pub hash: u32,
    pub rdb_block_offset: usize,
    pub original_data_offset: u32,
    pub original_bin_offset: Option<u32>,
    pub original_bin_size: Option<u32>,
    pub rdb_tail_offset: Option<usize>,
    pub original_tail: Option<String>,
    pub virtual_prefix: Option<Vec<u8>>,
}

pub fn build_virtualization_table_from_source(
    scan: &ArchiveScan<'_>,
    file_name: &str,
    source: ReplacementSource,
    mod_size: u64,
) -> Option<VirtualReplacement> {
    scan.files
        .iter()
        .find(|file| file.file_name.eq_ignore_ascii_case(file_name))
        .and_then(|file| build_replacement(scan, file, source, mod_size))
}

fn build_replacement(
    scan: &ArchiveScan<'_>,
    file: &super::VirtualizedFile<'_>,
    source: ReplacementSource,
    mod_size: u64,
) -> Option<VirtualReplacement> {
    let hash = file.hash?;
    let block = file.block?;
    let tail = parse_block_tail(block);
    let rdb_tail_offset = (block.field_10 != 0)
        .then(|| block.offset + block.length as usize - block.field_10 as usize);

    Some(VirtualReplacement {
        archive_name: scan.archive_name.clone(),
        file_name: file.file_name.clone(),
        source,
        mod_size: Some(mod_size),
        hash,
        rdb_block_offset: block.offset,
        original_data_offset: block.data_offset,
        original_bin_offset: tail.as_ref().map(|tail| tail.part_a),
        original_bin_size: tail.as_ref().map(|tail| tail.part_b),
        rdb_tail_offset,
        original_tail: tail.map(|tail| tail.raw),
        virtual_prefix: build_virtual_prefix(block),
    })
}

fn build_virtual_prefix(block: &RdbBlock) -> Option<Vec<u8>> {
    let address_len = block.field_10 as usize;
    if address_len == 0 || address_len > block.raw.len() {
        return None;
    }
    let prefix_len = block.raw.len().checked_sub(address_len)?;
    Some(block.raw[..prefix_len].to_vec())
}

#[derive(Debug, Default)]
pub struct VirtualManager {
    replacements: Vec<VirtualReplacement>,
    archive_replacements: BTreeMap<String, Vec<usize>>,
    lookup: Vec<ReplacementLookup>,
    handles: VirtualHandleTable,
}

#[derive(Debug)]
struct ReplacementLookup {
    index: usize,
    file_name: String,
    hash_tag: String,
}

impl VirtualManager {
    pub fn new(replacements: Vec<VirtualReplacement>) -> Self {
        let archive_replacements = index_replacements_by_archive(&replacements);
        let lookup = replacements
            .iter()
            .enumerate()
            .map(|(index, replacement)| ReplacementLookup {
                index,
                file_name: replacement.file_name.to_ascii_lowercase(),
                hash_tag: format!("0x{:08x}", replacement.hash),
            })
            .collect();
        Self {
            replacements,
            archive_replacements,
            lookup,
            handles: VirtualHandleTable::new(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.replacements.is_empty()
    }

    pub fn open_by_path_fragment_with_replacement(
        &mut self,
        path: &str,
    ) -> std::io::Result<Option<(super::VirtualHandle, VirtualReplacement)>> {
        let Some(replacement) = self.find_replacement_by_path_fragment(path).cloned() else {
            return Ok(None);
        };
        let handle = self.handles.open(&replacement)?;
        Ok(Some((handle, replacement)))
    }

    pub fn read(
        &mut self,
        handle: super::VirtualHandle,
        buffer: &mut [u8],
    ) -> std::io::Result<usize> {
        self.handles.read(handle, buffer)
    }

    pub fn seek(
        &mut self,
        handle: super::VirtualHandle,
        position: SeekFrom,
    ) -> std::io::Result<u64> {
        self.handles.seek(handle, position)
    }

    pub fn size(&self, handle: super::VirtualHandle) -> std::io::Result<u64> {
        self.handles.size(handle)
    }

    pub fn close(&mut self, handle: super::VirtualHandle) -> bool {
        self.handles.close(handle)
    }

    pub fn patch_archive_index_external_flags(
        &self,
        archive_name: &str,
        read_offset: u64,
        buffer: &mut [u8],
    ) -> usize {
        let mut patched = 0;
        for replacement in self.replacements_for_archive(archive_name) {
            if patch_replacement_external_size(replacement, read_offset, buffer) {
                patched += 1;
            }
            if patch_replacement_external_flag(replacement, read_offset, buffer) {
                patched += 1;
            }
        }
        patched
    }

    fn find_replacement_by_path_fragment(&self, path: &str) -> Option<&VirtualReplacement> {
        let path = path.to_ascii_lowercase();
        let lookup = self
            .lookup
            .iter()
            .find(|lookup| path.contains(&lookup.file_name) || path.contains(&lookup.hash_tag))?;
        self.replacements.get(lookup.index)
    }

    fn replacements_for_archive(
        &self,
        archive_name: &str,
    ) -> impl Iterator<Item = &VirtualReplacement> {
        let archive_name = archive_name.to_ascii_lowercase();
        self.archive_replacements
            .get(&archive_name)
            .into_iter()
            .flat_map(|indexes| indexes.iter())
            .filter_map(|index| self.replacements.get(*index))
    }
}

fn index_replacements_by_archive(
    replacements: &[VirtualReplacement],
) -> BTreeMap<String, Vec<usize>> {
    let mut by_archive = BTreeMap::new();
    for (index, replacement) in replacements.iter().enumerate() {
        by_archive
            .entry(replacement.archive_name.to_ascii_lowercase())
            .or_insert_with(Vec::new)
            .push(index);
    }
    by_archive
}

fn patch_replacement_external_size(
    replacement: &VirtualReplacement,
    read_offset: u64,
    buffer: &mut [u8],
) -> bool {
    let Some(mod_size) = replacement.mod_size else {
        return false;
    };
    patch_field(
        replacement.rdb_block_offset as u64 + 0x18,
        read_offset,
        buffer,
        &mod_size.to_le_bytes(),
    )
}

fn patch_replacement_external_flag(
    replacement: &VirtualReplacement,
    read_offset: u64,
    buffer: &mut [u8],
) -> bool {
    patch_field(
        replacement.rdb_block_offset as u64 + 0x2c,
        read_offset,
        buffer,
        &0x10000u32.to_le_bytes(),
    )
}

fn patch_field(field_offset: u64, read_offset: u64, buffer: &mut [u8], value: &[u8]) -> bool {
    if field_offset < read_offset {
        return false;
    }
    let buffer_offset = (field_offset - read_offset) as usize;
    let Some(target) = buffer.get_mut(buffer_offset..buffer_offset + value.len()) else {
        return false;
    };
    if target == value {
        return false;
    }
    target.copy_from_slice(value);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn replacement(archive_name: &str, rdb_block_offset: usize) -> VirtualReplacement {
        VirtualReplacement {
            archive_name: archive_name.to_string(),
            file_name: "modded.g1t".to_string(),
            source: ReplacementSource::file(PathBuf::from("modded.g1t")),
            mod_size: Some(0x1234),
            hash: 0x1234_5678,
            rdb_block_offset,
            original_data_offset: 0,
            original_bin_offset: Some(0x1000),
            original_bin_size: Some(0x2000),
            rdb_tail_offset: None,
            original_tail: None,
            virtual_prefix: None,
        }
    }

    #[test]
    fn index_external_flag_patch_matches_old_loader_fields() {
        let manager = VirtualManager::new(vec![replacement("CharacterEditor", 0x40)]);
        let mut buffer = vec![0xcc; 0x80];

        let patched = manager.patch_archive_index_external_flags("CharacterEditor", 0, &mut buffer);

        assert_eq!(patched, 2);
        assert_eq!(&buffer[0x58..0x60], &0x1234u64.to_le_bytes());
        assert_eq!(&buffer[0x6c..0x70], &0x10000u32.to_le_bytes());
    }
}
