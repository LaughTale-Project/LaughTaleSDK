use super::{
    ArchiveScan, ModAsset, RdbBlock, ReplacementSource, VirtualHandleTable, parse_block_tail,
};
use std::collections::{BTreeMap, HashMap};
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
    pub virtual_bin_offset: Option<u64>,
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
        .and_then(|file| build_replacement(scan, file, source, Some(mod_size)))
}

pub fn build_virtualization_table_from_assets(
    scan: &ArchiveScan<'_>,
    assets: &[ModAsset],
) -> Vec<VirtualReplacement> {
    let assets_by_name = assets
        .iter()
        .map(|asset| (asset.file_name.to_ascii_lowercase(), asset))
        .collect::<HashMap<_, _>>();
    scan.files
        .iter()
        .filter_map(|file| {
            let source = assets_by_name
                .get(&file.file_name.to_ascii_lowercase())?
                .source
                .clone();
            build_replacement(scan, file, source, None)
        })
        .collect()
}

pub fn attach_mod_file_sizes(
    replacements: Vec<VirtualReplacement>,
) -> std::io::Result<Vec<VirtualReplacement>> {
    replacements.into_iter().map(attach_mod_file_size).collect()
}

fn attach_mod_file_size(
    mut replacement: VirtualReplacement,
) -> std::io::Result<VirtualReplacement> {
    replacement.mod_size = Some(replacement.source.payload_size()?);
    Ok(replacement)
}
pub fn assign_virtual_bin_offsets(
    mut replacements: Vec<VirtualReplacement>,
    archive_name: &str,
    base_offset: u64,
) -> Vec<VirtualReplacement> {
    let mut next_offset = align_virtual_offset(base_offset);
    for replacement in replacements
        .iter_mut()
        .filter(|replacement| replacement.archive_name.eq_ignore_ascii_case(archive_name))
    {
        let Some(mod_size) = replacement.mod_size else {
            continue;
        };
        replacement.virtual_bin_offset = Some(next_offset);
        next_offset = align_virtual_offset(next_offset + mod_size);
    }
    replacements
}

fn align_virtual_offset(offset: u64) -> u64 {
    (offset + 0xffff) & !0xffff
}

fn build_replacement(
    scan: &ArchiveScan<'_>,
    file: &super::VirtualizedFile<'_>,
    source: ReplacementSource,
    mod_size: Option<u64>,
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
        mod_size,
        hash,
        rdb_block_offset: block.offset,
        original_data_offset: block.data_offset,
        original_bin_offset: tail.as_ref().map(|tail| tail.part_a),
        original_bin_size: tail.as_ref().map(|tail| tail.part_b),
        virtual_bin_offset: None,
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

    pub fn replace_replacements(&mut self, replacements: Vec<VirtualReplacement>) {
        self.archive_replacements = index_replacements_by_archive(&replacements);
        self.lookup = replacements
            .iter()
            .enumerate()
            .map(|(index, replacement)| ReplacementLookup {
                index,
                file_name: replacement.file_name.to_ascii_lowercase(),
                hash_tag: format!("0x{:08x}", replacement.hash),
            })
            .collect();
        self.replacements = replacements;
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

    pub fn data_read_hits(
        &self,
        archive_name: &str,
        read_offset: u64,
        read_len: usize,
    ) -> Vec<&VirtualReplacement> {
        let read_end = read_offset + read_len as u64;
        self.replacements_for_archive(archive_name)
            .filter(|replacement| {
                let Some(start) = replacement.original_bin_offset.map(u64::from) else {
                    return false;
                };
                let Some(size) = replacement.original_bin_size.map(u64::from) else {
                    return false;
                };
                let end = start + size;
                read_offset < end && start < read_end
            })
            .collect()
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
            virtual_bin_offset: None,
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

    #[test]
    fn data_read_hits_match_original_bin_ranges() {
        let manager = VirtualManager::new(vec![replacement("CharacterEditor", 0x40)]);

        let hits = manager.data_read_hits("CharacterEditor", 0x1800, 0x20);
        let misses = manager.data_read_hits("CharacterEditor", 0x3000, 0x20);

        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].hash, 0x1234_5678);
        assert!(misses.is_empty());
    }

    #[test]
    fn virtual_bin_offsets_are_assigned_like_original_patcher() {
        let replacements = assign_virtual_bin_offsets(
            vec![
                replacement("CharacterEditor", 0x40),
                replacement("ScreenLayout", 0x80),
            ],
            "CharacterEditor",
            0x10001,
        );

        assert_eq!(replacements[0].virtual_bin_offset, Some(0x20000));
        assert_eq!(replacements[1].virtual_bin_offset, None);
    }
}
