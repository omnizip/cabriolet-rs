//! LIT (Microsoft Reader) reader, ported from
//! `cabriolet/lit/{parser,decompressor}.rb`.
//!
//! A LIT file has a 40-byte primary header followed by piece descriptors
//! pointing at the directory (`IFCM` + `AOLL` chunks), GUIDs, and the
//! DataSpace content. The content offset is the end of the furthest
//! piece; section 0 holds uncompressed files, section 1/2/3 are
//! transform layers named by the `::DataSpace/NameList` entry.
//!
//! DES-encrypted (DRM) sections are recognised and reported as
//! unsupported.

use crate::error::{Error, Result};

/// LIT signature.
pub const SIGNATURE: &[u8] = b"ITOLITLS";

/// `IFCM` tag (`"IFCM"` little-endian).
pub const TAG_IFCM: u32 = 0x4D43_4649;
/// `AOLL` tag (`"AOLL"` little-endian).
pub const TAG_AOLL: u32 = 0x4C4C_4F41;
/// `LZXC` tag (`"LZXC"` little-endian).
pub const TAG_LZXC: u32 = 0x4358_5A4C;

/// DES-encrypt transform GUID.
pub const GUID_DESENCRYPT: &str = "{67F6E4A2-60BF-11D3-8540-00C04F58C3CF}";
/// LZX-compress transform GUID.
pub const GUID_LZXCOMPRESS: &str = "{0A9007C6-4076-11D3-8789-0000F8105754}";

const NAMELIST_PATH: &str = "::DataSpace/NameList";
const MANIFEST_PATH: &str = "/manifest";

/// A piece descriptor from the primary header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LitPiece {
    pub offset: u64,
    pub size: u64,
}

/// One internal directory entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LitDirectoryEntry {
    pub name: String,
    pub section: u32,
    pub offset: u64,
    pub size: u64,
}

/// Parsed directory (`IFCM` chunk collection).
#[derive(Debug, Clone, Default)]
pub struct LitDirectory {
    pub num_chunks: u32,
    pub chunk_size: u32,
    pub entries: Vec<LitDirectoryEntry>,
}

impl LitDirectory {
    /// Find an entry by its internal path.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&LitDirectoryEntry> {
        self.entries.iter().find(|e| e.name == name)
    }
}

/// Parsed transform-section metadata.
#[derive(Debug, Clone, Default)]
pub struct LitSection {
    /// Section id (index into the NameList).
    pub id: usize,
    /// Section name from `::DataSpace/NameList`.
    pub name: String,
    /// Transform GUIDs in application order.
    pub transforms: Vec<String>,
    /// DES encryption present.
    pub encrypted: bool,
    /// LZX compression present.
    pub compressed: bool,
    /// LZX window size in bits, when parsed.
    pub window_size: Option<u32>,
    /// Uncompressed length from the ResetTable.
    pub uncompressed_length: u64,
    /// Compressed length from the ResetTable.
    pub compressed_length: u64,
    /// Reset interval from the ResetTable.
    pub reset_interval: u32,
    /// Reset-table compressed offsets (after the initial zero entry).
    pub reset_table: Vec<u32>,
}

/// One manifest mapping entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LitManifestMapping {
    pub offset: u32,
    pub internal_name: String,
    pub original_name: String,
    pub content_type: String,
    pub group: usize,
}

/// Parsed manifest.
#[derive(Debug, Clone, Default)]
pub struct LitManifest {
    pub mappings: Vec<LitManifestMapping>,
}

impl LitManifest {
    /// Find the mapping for an internal filename.
    #[must_use]
    pub fn find_by_internal(&self, name: &str) -> Option<&LitManifestMapping> {
        self.mappings.iter().find(|m| m.internal_name == name)
    }
}

/// Parsed LIT file.
#[derive(Debug, Clone)]
pub struct Lit {
    /// Primary header version.
    pub version: u32,
    /// Header GUID.
    pub header_guid: [u8; 16],
    /// Piece descriptors.
    pub pieces: Vec<LitPiece>,
    /// Content section byte offset (after the furthest piece).
    pub content_offset: u64,
    /// Directory from piece 1.
    pub directory: Option<LitDirectory>,
    /// Sections indexed by directory section id.
    pub sections: Vec<Option<LitSection>>,
    /// Manifest mappings.
    pub manifest: Option<LitManifest>,
    /// DRM level (`1` when a DES transform is present).
    pub drm_level: u32,
    data: Vec<u8>,
}

fn u32le(data: &[u8], offset: usize) -> Result<u32> {
    data.get(offset..offset + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or(Error::UnexpectedEof { what: "LIT field" })
}

fn u64le(data: &[u8], offset: usize) -> Result<u64> {
    let lo = u64::from(u32le(data, offset)?);
    let hi = u64::from(u32le(data, offset + 4)?);
    Ok(lo | (hi << 32))
}

fn invalid(field: &'static str, value: u32) -> Error {
    Error::InvalidField { field, value }
}

fn read_encint(data: &[u8], pos: &mut usize, end: usize) -> Option<u64> {
    if *pos >= end {
        return None;
    }
    let mut value = 0u64;
    let mut bytes_read = 0usize;
    loop {
        if *pos >= end || bytes_read >= end - *pos {
            return None;
        }
        let byte = data[*pos];
        *pos += 1;
        bytes_read += 1;
        value = (value << 7) | u64::from(byte & 0x7F);
        if byte & 0x80 == 0 {
            break;
        }
        if bytes_read >= 10 {
            return None;
        }
    }
    Some(value)
}

fn format_guid(bytes: &[u8]) -> String {
    if bytes.len() < 16 {
        return String::new();
    }
    let p0 = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let p1 = u16::from_le_bytes([bytes[4], bytes[5]]);
    let p2 = u16::from_le_bytes([bytes[6], bytes[7]]);
    let p3 = u16::from_be_bytes([bytes[8], bytes[9]]);
    let p4: String = bytes[10..16].iter().map(|b| format!("{b:02X}")).collect();
    format!("{{{p0:08X}-{p1:04X}-{p2:04X}-{p3:04X}-{p4}}}")
}

impl Lit {
    /// Parse a LIT file.
    ///
    /// # Errors
    ///
    /// Returns signature/field/EOF errors for malformed input.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < 40 {
            return Err(Error::UnexpectedEof {
                what: "LIT primary header",
            });
        }
        if &data[0..8] != SIGNATURE {
            return Err(Error::InvalidSignature {
                expected: "ITOLITLS".to_string(),
                got: format!("{:02X?}", &data[0..8]),
            });
        }
        let version = u32le(&data, 8)?;
        if version != 1 {
            return Err(invalid("LIT version", version));
        }
        let num_pieces = u32le(&data, 16)? as usize;
        let mut header_guid = [0u8; 16];
        header_guid.copy_from_slice(&data[24..40]);

        let mut pieces = Vec::with_capacity(num_pieces);
        for i in 0..num_pieces {
            let base = 40 + i * 16;
            let offset_high = u32le(&data, base + 4)?;
            let size_high = u32le(&data, base + 12)?;
            if offset_high != 0 || size_high != 0 {
                return Err(invalid("LIT 64-bit piece values", i as u32));
            }
            pieces.push(LitPiece {
                offset: u64::from(u32le(&data, base)?),
                size: u64::from(u32le(&data, base + 8)?),
            });
        }

        let content_end = pieces
            .iter()
            .map(|p| p.offset.saturating_add(p.size))
            .max()
            .unwrap_or(40 + (num_pieces as u64) * 16);

        let directory = if pieces.len() > 1 {
            let piece = pieces[1];
            let start = usize::try_from(piece.offset).unwrap_or(usize::MAX);
            let len = usize::try_from(piece.size).unwrap_or(0);
            match data.get(start..start.saturating_add(len)) {
                Some(piece_data) => Some(parse_directory(piece_data)?),
                None => {
                    return Err(Error::UnexpectedEof {
                        what: "LIT directory piece",
                    })
                }
            }
        } else {
            None
        };

        let mut lit = Self {
            version,
            header_guid,
            pieces,
            content_offset: content_end,
            directory,
            sections: Vec::new(),
            manifest: None,
            drm_level: 0,
            data,
        };
        lit.parse_sections();
        lit.parse_manifest();
        Ok(lit)
    }

    /// Parse from a borrowed slice (copies the data).
    ///
    /// # Errors
    ///
    /// Same as [`Lit::parse`].
    pub fn from_bytes(data: &[u8]) -> Result<Self> {
        Self::parse(data.to_vec())
    }

    fn entry_bytes(&self, entry: &LitDirectoryEntry) -> Result<Vec<u8>> {
        let start = usize::try_from(self.content_offset.saturating_add(entry.offset))
            .map_err(|_| invalid("LIT entry offset", 0))?;
        let len = usize::try_from(entry.size).map_err(|_| invalid("LIT entry size", 0))?;
        let end = start
            .checked_add(len)
            .ok_or_else(|| invalid("LIT entry size", 0))?;
        self.data
            .get(start..end)
            .map(<[u8]>::to_vec)
            .ok_or(Error::UnexpectedEof {
                what: "LIT entry data",
            })
    }

    fn section_names(&self) -> Vec<String> {
        let Some(dir) = &self.directory else {
            return Vec::new();
        };
        let Some(entry) = dir.find(NAMELIST_PATH) else {
            return Vec::new();
        };
        let Ok(data) = self.entry_bytes(entry) else {
            return Vec::new();
        };
        if data.len() < 4 {
            return Vec::new();
        }
        let num_sections = usize::from(u16::from_le_bytes([data[2], data[3]]));
        let mut names = Vec::new();
        let mut pos = 4usize;
        for _ in 0..num_sections {
            let Some(len_b) = data.get(pos..pos + 2) else {
                break;
            };
            let units = usize::from(u16::from_le_bytes([len_b[0], len_b[1]]));
            pos += 2;
            let Some(name_bytes) = data.get(pos..pos + units * 2) else {
                break;
            };
            let units_le: Vec<u16> = name_bytes
                .chunks_exact(2)
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .collect();
            names.push(String::from_utf16_lossy(&units_le));
            pos += units * 2 + 2;
        }
        names
    }

    fn parse_sections(&mut self) {
        let Some(dir) = self.directory.clone() else {
            return;
        };
        let mut ids: Vec<usize> = dir
            .entries
            .iter()
            .filter(|e| e.section != 0)
            .map(|e| e.section as usize)
            .collect();
        ids.sort_unstable();
        ids.dedup();
        if ids.is_empty() {
            return;
        }
        let max_id = *ids.last().unwrap_or(&0);
        let names = self.section_names();
        let mut sections: Vec<Option<LitSection>> = (0..=max_id).map(|_| None).collect();
        for &id in &ids {
            let name = names
                .get(id)
                .cloned()
                .unwrap_or_else(|| format!("Section{id}"));
            let mut section = LitSection {
                id,
                name: name.clone(),
                ..LitSection::default()
            };
            let transform_path = format!("::DataSpace/Storage/{name}/Transform/List");
            if let Some(entry) = dir.find(&transform_path) {
                if let Ok(transform_data) = self.entry_bytes(entry) {
                    for chunk in transform_data.chunks_exact(16) {
                        let guid = format_guid(chunk);
                        if guid == GUID_DESENCRYPT {
                            section.encrypted = true;
                            self.drm_level = 1;
                        }
                        if guid == GUID_LZXCOMPRESS {
                            section.compressed = true;
                        }
                        section.transforms.push(guid);
                    }
                }
            }
            if section.compressed {
                let control_path = format!("::DataSpace/Storage/{name}/ControlData");
                if let Some(entry) = dir.find(&control_path) {
                    if let Ok(control_data) = self.entry_bytes(entry) {
                        if let Some(window_size) = parse_lzx_control(&control_data) {
                            section.window_size = Some(window_size);
                        }
                    }
                }
                let reset_path = format!(
                    "::DataSpace/Storage/{name}/Transform/{GUID_LZXCOMPRESS}/InstanceData/ResetTable"
                );
                if let Some(entry) = dir.find(&reset_path) {
                    if let Ok(reset_data) = self.entry_bytes(entry) {
                        parse_reset_table(&reset_data, &mut section);
                    }
                }
            }
            sections[id] = Some(section);
        }
        self.sections = sections;
    }

    fn parse_manifest(&mut self) {
        let Some(dir) = self.directory.clone() else {
            return;
        };
        let Some(entry) = dir.find(MANIFEST_PATH) else {
            return;
        };
        let Ok(data) = self.entry_bytes(entry) else {
            return;
        };
        self.manifest = Some(parse_manifest_data(&data));
    }

    /// Find a directory entry by its internal path.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<&LitDirectoryEntry> {
        self.directory.as_ref()?.find(name)
    }

    /// Extract a file by internal name. Section-0 files are returned
    /// verbatim; encrypted sections are rejected as unsupported.
    ///
    /// # Errors
    ///
    /// [`Error::Unsupported`] for DRM-encrypted files and structure
    /// errors for missing entries.
    pub fn extract_file(&self, internal_name: &str) -> Result<Vec<u8>> {
        let Some(entry) = self.find(internal_name) else {
            return Err(Error::Unsupported {
                what: format!("LIT file not found: {internal_name}"),
            });
        };
        if entry.section == 0 {
            return self.entry_bytes(entry);
        }
        let section = self
            .sections
            .get(entry.section as usize)
            .and_then(Option::as_ref)
            .ok_or_else(|| invalid("LIT section", entry.section))?;
        if section.encrypted {
            return Err(Error::Unsupported {
                what: format!(
                    "DES-encrypted LIT section {} (DRM level {})",
                    section.name, self.drm_level
                ),
            });
        }
        Err(Error::Unsupported {
            what: format!("LIT section {} transform chain", section.name),
        })
    }
}

fn parse_directory(piece: &[u8]) -> Result<LitDirectory> {
    if piece.len() < 32 {
        return Err(Error::UnexpectedEof {
            what: "LIT IFCM header",
        });
    }
    let tag = u32le(piece, 0)?;
    if tag != TAG_IFCM {
        return Err(invalid("LIT IFCM tag", tag));
    }
    let chunk_size = u32le(piece, 8)?;
    let num_chunks = u32le(piece, 24)?;
    let mut directory = LitDirectory {
        num_chunks,
        chunk_size,
        entries: Vec::new(),
    };
    let chunk_size_usize = chunk_size as usize;
    if chunk_size_usize == 0 {
        return Ok(directory);
    }
    for chunk_idx in 0..num_chunks as usize {
        let start = 32 + chunk_idx * chunk_size_usize;
        let Some(chunk) = piece.get(start..start + chunk_size_usize) else {
            break;
        };
        if chunk.len() < 48 {
            continue;
        }
        let chunk_tag = u32le(chunk, 0)?;
        if chunk_tag != TAG_AOLL {
            continue;
        }
        let quickref_offset = u32le(chunk, 4)? as usize;
        let data_size = chunk_size_usize.saturating_sub(quickref_offset + 48);
        let data_end = 48 + data_size;
        let mut pos = 48usize;
        let entry_end = data_end.min(chunk.len());
        while pos < entry_end {
            let Some(name_len) = read_encint(chunk, &mut pos, entry_end) else {
                break;
            };
            let name_len = name_len as usize;
            if pos.saturating_add(name_len) > entry_end {
                break;
            }
            let name = String::from_utf8_lossy(&chunk[pos..pos + name_len]).into_owned();
            pos += name_len;
            let (Some(section), Some(offset), Some(size)) = (
                read_encint(chunk, &mut pos, entry_end),
                read_encint(chunk, &mut pos, entry_end),
                read_encint(chunk, &mut pos, entry_end),
            ) else {
                break;
            };
            directory.entries.push(LitDirectoryEntry {
                name,
                section: sec_u32(section),
                offset,
                size,
            });
        }
    }
    Ok(directory)
}

fn sec_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn parse_lzx_control(data: &[u8]) -> Option<u32> {
    // Some sections carry a 16-byte preamble before the 32-byte
    // LZXControlData (num_dwords, LZXC, constant, window_size_code, …).
    let base = if data.len() >= 8 && data[4..8] == TAG_LZXC.to_le_bytes() {
        0
    } else if data.len() >= 24 && data[20..24] == TAG_LZXC.to_le_bytes() {
        16
    } else {
        return None;
    };
    let code = u32::from_le_bytes(data.get(base + 12..base + 16)?.try_into().ok()?);
    let mut window_size = 15u32;
    let mut code = code;
    while code > 0 {
        code >>= 1;
        window_size += 1;
    }
    Some(window_size)
}

fn parse_reset_table(data: &[u8], section: &mut LitSection) {
    if data.len() < 40 {
        return;
    }
    let num_entries = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let header_length = u32::from_le_bytes([data[12], data[13], data[14], data[15]]) as usize;
    section.uncompressed_length = u64le(data, 16).unwrap_or(0);
    section.compressed_length = u64le(data, 24).unwrap_or(0);
    section.reset_interval = u32le(data, 32).unwrap_or(0);
    let mut pos = header_length + 8;
    for _ in 0..num_entries.saturating_sub(1) {
        if pos + 8 > data.len() {
            break;
        }
        let low = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
        let high = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        if high != 0 {
            break;
        }
        section.reset_table.push(low);
        pos += 8;
    }
}

fn parse_manifest_data(data: &[u8]) -> LitManifest {
    let mut manifest = LitManifest::default();
    let mut pos = 0usize;
    while pos < data.len() {
        let dir_length = usize::from(data[pos]);
        pos += 1;
        if dir_length == 0 {
            break;
        }
        pos += dir_length;
        for group in 0..4usize {
            if pos + 4 > data.len() {
                break;
            }
            let num_files =
                u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
                    as usize;
            pos += 4;
            for _ in 0..num_files {
                let Some((mapping, consumed)) = parse_manifest_entry(data, pos, group) else {
                    break;
                };
                manifest.mappings.push(mapping);
                pos += consumed;
            }
        }
    }
    manifest
}

fn parse_manifest_entry(
    data: &[u8],
    pos: usize,
    group: usize,
) -> Option<(LitManifestMapping, usize)> {
    if pos + 5 > data.len() {
        return None;
    }
    let start = pos;
    let offset = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]]);
    let mut p = pos + 4;
    let internal_length = usize::from(data[p]);
    p += 1;
    if p + internal_length > data.len() {
        return None;
    }
    let internal_name = String::from_utf8_lossy(&data[p..p + internal_length]).into_owned();
    p += internal_length;
    if p >= data.len() {
        return None;
    }
    let original_length = usize::from(data[p]);
    p += 1;
    if p + original_length > data.len() {
        return None;
    }
    let original_name = String::from_utf8_lossy(&data[p..p + original_length]).into_owned();
    p += original_length;
    if p >= data.len() {
        return None;
    }
    let type_length = usize::from(data[p]);
    p += 1;
    if p + type_length > data.len() {
        return None;
    }
    let content_type = String::from_utf8_lossy(&data[p..p + type_length]).into_owned();
    p += type_length;
    p += 1; // terminator
    Some((
        LitManifestMapping {
            offset,
            internal_name,
            original_name,
            content_type,
            group,
        },
        p.saturating_sub(start),
    ))
}
