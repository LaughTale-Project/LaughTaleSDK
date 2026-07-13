//! Small standalone utility for OPPW4 `LINKDATA_A.BIN` archives and extracted movesets.

use std::{env, fs, io::Read, path::PathBuf, process};

use flate2::read::ZlibDecoder;
use serde::Serialize;

const LINKDATA_MAGIC: u32 = 0x0007_7df9;
const TABLE_OFFSET: usize = 0x10;
const RECORD_SIZE: usize = 0x10;
const OFFSET_GRANULARITY: usize = 0x100;
const MOVESET_SECTION_COUNT: usize = 18;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        process::exit(1);
    }
}

fn run() -> Result<(), String> {
    match Args::parse(env::args().skip(1).collect())? {
        Args::Extract(args) => extract(args),
        Args::Json(args) => write_json(args),
    }
}

enum Args {
    Extract(ExtractArgs),
    Json(JsonArgs),
}

struct ExtractArgs {
    archive_path: PathBuf,
    out_dir: PathBuf,
    include_all: bool,
}

struct JsonArgs {
    payload_path: PathBuf,
    out_path: Option<PathBuf>,
}

impl Args {
    fn parse(raw: Vec<String>) -> Result<Self, String> {
        let Some((command, arguments)) = raw.split_first() else {
            return Err(usage());
        };
        match command.as_str() {
            "extract" => ExtractArgs::parse(arguments).map(Self::Extract),
            "json" => JsonArgs::parse(arguments).map(Self::Json),
            _ => Err(usage()),
        }
    }
}

impl ExtractArgs {
    fn parse(raw: &[String]) -> Result<Self, String> {
        let Some((archive_path, flags)) = raw.split_first() else {
            return Err(usage());
        };
        let mut out_dir = None;
        let mut include_all = false;
        let mut index = 0;
        while index < flags.len() {
            match flags[index].as_str() {
                "--out" | "-o" => {
                    index += 1;
                    out_dir = flags.get(index).map(PathBuf::from);
                    if out_dir.is_none() {
                        return Err(usage());
                    }
                }
                "--all" => include_all = true,
                _ => return Err(usage()),
            }
            index += 1;
        }
        Ok(Self {
            archive_path: PathBuf::from(archive_path),
            out_dir: out_dir.ok_or_else(usage)?,
            include_all,
        })
    }
}

impl JsonArgs {
    fn parse(raw: &[String]) -> Result<Self, String> {
        let Some((payload_path, flags)) = raw.split_first() else {
            return Err(usage());
        };
        let mut out_path = None;
        let mut index = 0;
        while index < flags.len() {
            if !matches!(flags[index].as_str(), "--out" | "-o") {
                return Err(usage());
            }
            index += 1;
            out_path = flags.get(index).map(PathBuf::from);
            if out_path.is_none() {
                return Err(usage());
            }
            index += 1;
        }
        Ok(Self {
            payload_path: PathBuf::from(payload_path),
            out_path,
        })
    }
}

fn usage() -> String {
    [
        "usage:",
        "  linkdata-dumper extract <LINKDATA_A.BIN> --out <directory> [--all]",
        "  linkdata-dumper json <payload.bin> [--out <file.json>]",
        "",
        "extract exports only 18-section moveset candidates by default; --all exports every entry.",
    ]
    .join("\n")
}

fn extract(args: ExtractArgs) -> Result<(), String> {
    let archive = fs::read(&args.archive_path)
        .map_err(|error| format!("cannot read {}: {error}", args.archive_path.display()))?;
    let entries = parse_archive(&archive)?;
    fs::create_dir_all(&args.out_dir)
        .map_err(|error| format!("cannot create {}: {error}", args.out_dir.display()))?;

    let mut exported = 0;
    for entry in &entries {
        let payload = inflate_entry(&archive, entry)?;
        let is_moveset = matches!(
            parse_sections(&payload),
            Ok(sections) if sections.len() == MOVESET_SECTION_COUNT
        );
        if !args.include_all && !is_moveset {
            continue;
        }
        let path = args.out_dir.join(format!("entry_{:04}.bin", entry.index));
        fs::write(&path, payload)
            .map_err(|error| format!("cannot write {}: {error}", path.display()))?;
        exported += 1;
    }
    println!("exported {exported} entries to {}", args.out_dir.display());
    Ok(())
}

fn write_json(args: JsonArgs) -> Result<(), String> {
    let payload = fs::read(&args.payload_path)
        .map_err(|error| format!("cannot read {}: {error}", args.payload_path.display()))?;
    let sections = parse_sections(&payload)?;
    let document = PayloadJson {
        payload_size: payload.len(),
        section_count: sections.len(),
        sections: sections
            .iter()
            .map(|section| JsonSection {
                index: section.index,
                offset: section.start,
                size: section.end - section.start,
                words: payload[section.start..section.end]
                    .chunks_exact(4)
                    .map(|word| {
                        format!(
                            "0x{:08x}",
                            u32::from_le_bytes([word[0], word[1], word[2], word[3]])
                        )
                    })
                    .collect(),
            })
            .collect(),
    };
    let json = serde_json::to_string_pretty(&document)
        .map_err(|error| format!("cannot serialize JSON: {error}"))?;
    match args.out_path {
        Some(path) => fs::write(&path, format!("{json}\n"))
            .map_err(|error| format!("cannot write {}: {error}", path.display())),
        None => {
            println!("{json}");
            Ok(())
        }
    }
}

#[derive(Clone, Copy)]
struct ArchiveEntry {
    index: usize,
    data_offset: usize,
    compressed_span: usize,
    uncompressed_size: usize,
}

fn parse_archive(bytes: &[u8]) -> Result<Vec<ArchiveEntry>, String> {
    if read_u32(bytes, 0)? != LINKDATA_MAGIC {
        return Err("invalid LINKDATA magic".to_string());
    }
    let count = read_u32(bytes, 4)? as usize;
    let table_end = TABLE_OFFSET.saturating_add(count.saturating_mul(RECORD_SIZE));
    if table_end > bytes.len() {
        return Err("truncated LINKDATA entry table".to_string());
    }
    (0..count)
        .map(|index| {
            let offset = TABLE_OFFSET + index * RECORD_SIZE;
            Ok(ArchiveEntry {
                index,
                data_offset: read_u32(bytes, offset)? as usize * OFFSET_GRANULARITY,
                compressed_span: read_u32(bytes, offset + 8)? as usize,
                uncompressed_size: read_u32(bytes, offset + 12)? as usize,
            })
        })
        .collect()
}

fn inflate_entry(archive: &[u8], entry: &ArchiveEntry) -> Result<Vec<u8>, String> {
    let end = entry.data_offset.saturating_add(entry.compressed_span);
    let source = archive
        .get(entry.data_offset..end)
        .ok_or_else(|| format!("entry {} is outside the archive", entry.index))?;
    if entry.uncompressed_size == 0 {
        return Ok(source.to_vec());
    }

    let expected = entry.uncompressed_size.min(read_u32(source, 0)? as usize);
    let mut cursor = 4;
    let mut output = Vec::with_capacity(expected);
    while output.len() < expected {
        let compressed_size = read_u32(source, cursor)? as usize;
        cursor += 4;
        let chunk_end = cursor.saturating_add(compressed_size);
        let chunk = source
            .get(cursor..chunk_end)
            .ok_or_else(|| format!("entry {} has a truncated zlib chunk", entry.index))?;
        ZlibDecoder::new(chunk)
            .read_to_end(&mut output)
            .map_err(|error| format!("entry {} cannot be decompressed: {error}", entry.index))?;
        cursor = chunk_end;
    }
    output.truncate(expected);
    Ok(output)
}

#[derive(Clone, Copy)]
struct Section {
    index: usize,
    start: usize,
    end: usize,
}

fn parse_sections(payload: &[u8]) -> Result<Vec<Section>, String> {
    let count = read_u32(payload, 0)? as usize;
    if count == 0 || count > 128 {
        return Err("payload does not have a valid section table".to_string());
    }
    let table_end = 4usize.saturating_add(count.saturating_mul(4));
    if table_end > payload.len() {
        return Err("payload has a truncated section table".to_string());
    }
    let offsets = (0..count)
        .map(|index| read_u32(payload, 4 + index * 4).map(|offset| offset as usize))
        .collect::<Result<Vec<_>, _>>()?;
    if offsets
        .iter()
        .any(|offset| *offset < table_end || *offset > payload.len())
    {
        return Err("payload has an invalid section offset".to_string());
    }
    Ok(offsets
        .iter()
        .enumerate()
        .map(|(index, start)| Section {
            index,
            start: *start,
            end: offsets
                .iter()
                .copied()
                .filter(|offset| offset > start)
                .min()
                .unwrap_or(payload.len()),
        })
        .collect())
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, String> {
    let word = bytes
        .get(offset..offset.saturating_add(4))
        .ok_or_else(|| format!("missing u32 at 0x{offset:x}"))?;
    Ok(u32::from_le_bytes([word[0], word[1], word[2], word[3]]))
}

#[derive(Serialize)]
struct PayloadJson {
    payload_size: usize,
    section_count: usize,
    sections: Vec<JsonSection>,
}

#[derive(Serialize)]
struct JsonSection {
    index: usize,
    offset: usize,
    size: usize,
    words: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_a_moveset_section_table() {
        let mut payload = vec![0_u8; 112];
        payload[0..4].copy_from_slice(&(MOVESET_SECTION_COUNT as u32).to_le_bytes());
        for index in 0..MOVESET_SECTION_COUNT {
            let offset = 76 + index / 2 * 4;
            payload[4 + index * 4..8 + index * 4].copy_from_slice(&(offset as u32).to_le_bytes());
        }
        let sections = parse_sections(&payload).expect("valid section table");
        assert_eq!(sections.len(), MOVESET_SECTION_COUNT);
        assert_eq!(sections[0].start, 76);
        assert_eq!(sections[0].end, 80);
    }
}
