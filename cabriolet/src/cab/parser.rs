//! CAB parser and extractor.

use crate::cab::structures::{self, CompressionMethod, File, Folder};
use crate::error::{Error, Result};

/// A parsed cabinet: header fields, folders, and file records.
#[derive(Debug, Clone)]
pub struct Cabinet {
    /// `cbCabinet`: total size of the cabinet.
    pub cabinet_size: u32,
    /// `setID`: identifier shared across a multi-cabinet set.
    pub set_id: u16,
    /// `cabinetIndex`: index within the set.
    pub cabinet_index: u16,
    /// Folder records in declaration order.
    pub folders: Vec<Folder>,
    /// File records in declaration order.
    pub files: Vec<File>,
    /// Raw bytes of the cabinet (all parsing and extraction read from here).
    pub data: Vec<u8>,
}

impl Cabinet {
    /// Parse a cabinet from its bytes.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < structures::CFHEADER_SIZE {
            return Err(Error::UnexpectedEof { what: "CFHEADER" });
        }
        if data[0..8] != structures::SIGNATURE {
            return Err(Error::InvalidSignature {
                expected: "MSCF\\0\\0\\0\\0".to_string(),
                got: data[0..8].iter().map(|b| format!("{b:02X}")).collect(),
            });
        }

        let u32le = |off: usize| -> Result<u32> {
            data.get(off..off + 4)
                .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")))
                .ok_or(Error::UnexpectedEof {
                    what: "CFHEADER field",
                })
        };
        let u16le = |off: usize| -> Result<u16> {
            data.get(off..off + 2)
                .map(|b| u16::from_le_bytes(b.try_into().expect("2 bytes")))
                .ok_or(Error::UnexpectedEof {
                    what: "CFHEADER field",
                })
        };

        let cabinet_size = u32le(12)?;
        let folders_offset = u32le(20)? as usize;
        let folders_count = u16le(30)? as usize;
        let files_header_count = u16le(32)? as usize;
        let header_flags = u16le(34)?;
        let set_id = u16le(36)?;
        let cabinet_index = u16le(38)?;

        let mut offset = structures::CFHEADER_SIZE;
        if header_flags & structures::flags::RESERVE_PRESENT != 0 {
            let cb_cf_header = u16le(offset + 2)? as usize;
            offset += 4 + cb_cf_header;
        }

        // Folder records are fixed size; each CFFOLDER ends with the
        // trailing `num_files` u16, hence CFFOLDER_SIZE + 2.
        let mut folders = Vec::with_capacity(folders_count);
        let mut folder_record = offset;
        for _ in 0..folders_count {
            let data_start = u32le(folder_record)?;
            let data_blocks = u16le(folder_record + 4)?;
            let type_compress = u16le(folder_record + 6)?;
            folders.push(Folder {
                data_start,
                data_blocks,
                type_compress,
                method: CompressionMethod::from_type_compress(type_compress)?,
                level: CompressionMethod::level_from_type_compress(type_compress),
            });
            folder_record += structures::CFFOLDER_SIZE + 2;
            if folder_record > data.len() {
                return Err(Error::UnexpectedEof {
                    what: "CFFOLDER record",
                });
            }
        }

        // File records begin after the folder records.
        let mut files = Vec::with_capacity(files_header_count);
        let mut file_record = folder_record.max(folders_offset);
        for _ in 0..files_header_count {
            if file_record + structures::CFFILE_SIZE > data.len() {
                return Err(Error::UnexpectedEof {
                    what: "CFFILE record",
                });
            }
            let size = u32le(file_record)?;
            let folder_offset = u32le(file_record + 4)?;
            let folder_index = u16le(file_record + 8)?;
            let date = u16le(file_record + 10)?;
            let time = u16le(file_record + 12)?;
            let attributes = u16le(file_record + 14)?;

            let name_start = file_record + structures::CFFILE_SIZE;
            let name_len =
                data[name_start..]
                    .iter()
                    .position(|&b| b == 0)
                    .ok_or(Error::UnexpectedEof {
                        what: "CFFILE name",
                    })?;
            let name =
                String::from_utf8_lossy(&data[name_start..name_start + name_len]).into_owned();
            files.push(File {
                size,
                folder_offset,
                folder_index,
                date,
                time,
                attributes,
                name,
            });
            file_record = name_start + name_len + 1;
        }

        Ok(Self {
            cabinet_size,
            set_id,
            cabinet_index,
            folders,
            files,
            data,
        })
    }

    /// Decompress and return the full folder stream (all data blocks
    /// concatenated).
    ///
    /// Only [`CompressionMethod::None`] is implemented so far; the block
    /// framing (4-byte checksum, 1 reserved byte, u16 compressed size) is
    /// the same for every method.
    pub fn folder_stream(&self, folder_index: usize) -> Result<Vec<u8>> {
        let folder = self.folders.get(folder_index).ok_or(Error::OutOfRange {
            kind: "folder",
            index: folder_index,
            count: self.folders.len(),
        })?;

        if folder.method != CompressionMethod::None {
            return Err(Error::UnsupportedMethod {
                method: match folder.method {
                    CompressionMethod::MsZip => "MSZIP",
                    CompressionMethod::Quantum => "Quantum",
                    CompressionMethod::Lzx => "LZX",
                    CompressionMethod::None => "none",
                },
                code: folder.type_compress & 0x000F,
            });
        }

        let mut offset = folder.data_start as usize;
        let mut out = Vec::new();
        for _ in 0..folder.data_blocks {
            // CFDATA: 4-byte checksum, 1 byte reserved, u16 compressed size.
            let Some(size_bytes) = self.data.get(offset + 5..offset + 7) else {
                return Err(Error::UnexpectedEof {
                    what: "CFDATA header",
                });
            };
            let compressed_size = u16::from_le_bytes(size_bytes.try_into().expect("2")) as usize;
            let payload = self
                .data
                .get(offset + 7..offset + 7 + compressed_size)
                .ok_or(Error::UnexpectedEof {
                    what: "CFDATA payload",
                })?;
            out.extend_from_slice(payload);
            offset += 7 + compressed_size;
        }
        Ok(out)
    }

    /// Extract one file by record index: slice the folder stream.
    pub fn extract_file(&self, index: usize) -> Result<Vec<u8>> {
        let file = self.files.get(index).ok_or(Error::OutOfRange {
            kind: "file",
            index,
            count: self.files.len(),
        })?;
        let stream = self.folder_stream(file.folder_index as usize)?;
        let start = file.folder_offset as usize;
        let end = start
            .checked_add(file.size as usize)
            .ok_or(Error::InvalidField {
                field: "folder_offset + size",
                value: file.size,
            })?;
        stream
            .get(start..end)
            .map(<[u8]>::to_vec)
            .ok_or(Error::UnexpectedEof {
                what: "file data inside folder stream",
            })
    }
}
