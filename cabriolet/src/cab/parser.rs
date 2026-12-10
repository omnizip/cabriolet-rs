//! CAB parser and extractor, matching the Ruby cabriolet parser exactly.
//!
//! Header layout note: the Ruby CFHeader record is 36 bytes — a 4-byte
//! `MSCF` signature followed by `reserved1` (4), `cabinet_size` (4),
//! `reserved2` (4), `files_offset` (4), `reserved3` (4), versions (2),
//! counts/flags/set/id (8). The semantic fields (files_offset, folder
//! and file counts, flags) sit at the same byte positions as the MS
//! cabinet spec's, so both real cabinets and Ruby-writer cabinets parse.
//! The spec's 8-byte signature prefix and `numFiles` u32 are never read.

use crate::cab::structures::{self, CompressionMethod, File, Folder};
use crate::error::{Error, Result};

/// A parsed cabinet: header fields, folders, and file records.
#[derive(Debug, Clone)]
pub struct Cabinet {
    /// `setID`: identifier shared across a multi-cabinet set.
    pub set_id: u16,
    /// `cabinetIndex`: index within the set.
    pub cabinet_index: u16,
    /// Folder records in declaration order.
    pub folders: Vec<Folder>,
    /// File records in declaration order.
    pub files: Vec<File>,
    /// Extra bytes between each CFDATA size field and its payload
    /// (header-level `dataReserve`).
    pub data_resv: u16,
    /// Raw bytes of the cabinet (all parsing and extraction read from here).
    pub data: Vec<u8>,
}

impl Cabinet {
    /// Parse a cabinet from its bytes.
    pub fn parse(data: Vec<u8>) -> Result<Self> {
        if data.len() < structures::CFHEADER_SIZE {
            return Err(Error::UnexpectedEof { what: "CFHEADER" });
        }
        if data[0..4] != structures::SIGNATURE {
            return Err(Error::InvalidSignature {
                expected: "MSCF".to_string(),
                got: data
                    .get(..4)
                    .map(|b| format!("{b:02X?}"))
                    .unwrap_or_default(),
            });
        }

        let u16le = |off: usize| -> Result<u16> {
            data.get(off..off + 2)
                .map(|b| u16::from_le_bytes(b.try_into().expect("2 bytes")))
                .ok_or(Error::UnexpectedEof {
                    what: "CFHEADER field",
                })
        };
        let u32le = |off: usize| -> Result<u32> {
            data.get(off..off + 4)
                .map(|b| u32::from_le_bytes(b.try_into().expect("4 bytes")))
                .ok_or(Error::UnexpectedEof {
                    what: "CFHEADER field",
                })
        };

        let folders_count = u16le(26)? as usize;
        let files_count = u16le(28)? as usize;
        let header_flags = u16le(30)?;
        let set_id = u16le(32)?;
        let cabinet_index = u16le(34)?;

        let mut offset = structures::CFHEADER_SIZE;
        let mut folder_resv: u16 = 0;
        let mut data_resv: u16 = 0;
        if header_flags & structures::flags::RESERVE_PRESENT != 0 {
            if offset + 4 > data.len() {
                return Err(Error::UnexpectedEof {
                    what: "CFHEADER reserve block",
                });
            }
            let header_resv = u16le(offset)? as usize;
            // Ruby reads the folder/data reserves as single bytes (the
            // spec's u16 data-reserve is truncated to one byte there).
            folder_resv = u16::from(data[offset + 2]);
            data_resv = u16::from(data[offset + 3]);
            offset += 4 + header_resv;
        }

        // Linked-cabinet names, when the flags say they are present: the
        // first string of each pair must be non-empty.
        if header_flags & structures::flags::PREV_CABINET != 0 {
            let _ = Self::read_string(&data, &mut offset, false)?;
            let _ = Self::read_string(&data, &mut offset, true)?;
        }
        if header_flags & structures::flags::NEXT_CABINET != 0 {
            let _ = Self::read_string(&data, &mut offset, false)?;
            let _ = Self::read_string(&data, &mut offset, true)?;
        }

        // Folder records: CFFOLDER (8 bytes) + per-folder reserve bytes.
        let mut folders = Vec::with_capacity(folders_count);
        let mut folder_record = offset;
        for _ in 0..folders_count {
            if folder_record + structures::CFFOLDER_SIZE > data.len() {
                return Err(Error::UnexpectedEof {
                    what: "CFFOLDER record",
                });
            }
            let data_start = u32le(folder_record)?;
            let data_blocks = u16le(folder_record + 4)?;
            let type_compress = u16le(folder_record + 6)?;
            folders.push(Folder {
                data_start,
                data_blocks,
                type_compress,
                method: CompressionMethod::from_type_compress(type_compress),
                level: CompressionMethod::level_from_type_compress(type_compress),
            });
            folder_record += structures::CFFOLDER_SIZE + usize::from(folder_resv);
        }

        // File records follow the folder records (the header's
        // files_offset field is informational and is not consulted,
        // mirroring the Ruby parser).
        let mut files = Vec::with_capacity(files_count);
        let mut file_record = folder_record;
        for _ in 0..files_count {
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
            set_id,
            cabinet_index,
            folders,
            files,
            data_resv,
            data,
        })
    }

    fn u16le_at(data: &[u8], off: usize) -> Result<u16> {
        data.get(off..off + 2)
            .map(|b| u16::from_le_bytes(b.try_into().expect("2 bytes")))
            .ok_or(Error::UnexpectedEof {
                what: "CFDATA field",
            })
    }

    /// Split a folder into its raw CFDATA payloads (framing only).
    ///
    /// CFDATA: 4-byte checksum, 1 reserved byte, u16 compressed size,
    /// optional data-reserve bytes, payload.
    pub fn folder_blocks(&self, folder_index: usize) -> Result<Vec<Vec<u8>>> {
        let folder = self.folders.get(folder_index).ok_or(Error::OutOfRange {
            kind: "folder",
            index: folder_index,
            count: self.folders.len(),
        })?;

        let mut offset = folder.data_start as usize;
        let mut blocks = Vec::with_capacity(folder.data_blocks as usize);
        for _ in 0..folder.data_blocks {
            if offset + structures::CFDATA_SIZE > self.data.len() {
                return Err(Error::UnexpectedEof {
                    what: "CFDATA header",
                });
            }
            let compressed_size = Self::u16le_at(&self.data, offset + 4)?;
            let payload_start = offset + structures::CFDATA_SIZE + usize::from(self.data_resv);
            let payload = self
                .data
                .get(payload_start..payload_start + usize::from(compressed_size))
                .ok_or(Error::UnexpectedEof {
                    what: "CFDATA payload",
                })?
                .to_vec();
            blocks.push(payload);
            offset = payload_start + usize::from(compressed_size);
        }
        Ok(blocks)
    }

    /// Decompress and return the full folder stream (all data blocks
    /// concatenated).
    pub fn folder_stream(&self, folder_index: usize) -> Result<Vec<u8>> {
        let folder = self.folders.get(folder_index).ok_or(Error::OutOfRange {
            kind: "folder",
            index: folder_index,
            count: self.folders.len(),
        })?;

        let payloads = self.folder_blocks(folder_index)?;
        let window_bits = u32::from((folder.type_compress >> 8) & 0x1F);
        let output_length = self
            .files
            .iter()
            .filter(|f| usize::from(f.folder_index) == folder_index)
            .map(|f| f.folder_offset as usize + f.size as usize)
            .max()
            .unwrap_or(0);
        match folder.method {
            CompressionMethod::None => Ok(payloads.into_iter().flatten().collect()),
            CompressionMethod::MsZip => {
                let refs: Vec<&[u8]> = payloads.iter().map(|p| p.as_slice()).collect();
                super::mszip::decode_folder(&refs)
            }
            CompressionMethod::Lzx => {
                let concatenated = payloads.concat();
                let mut decoder = super::lzx::LzxDecoder::new(
                    &concatenated,
                    window_bits,
                    0,
                    output_length,
                    false,
                )?;
                decoder.decode_folder()
            }
            CompressionMethod::Quantum => {
                let concatenated = payloads.concat();
                let mut decoder = super::quantum::QuantumDecoder::new(&concatenated, window_bits)?;
                decoder.decode_folder(output_length)
            }
            CompressionMethod::Unknown(code) => Err(Error::UnsupportedMethod {
                method: "unknown",
                code,
            }),
        }
    }

    /// Read a NUL-terminated string at `offset`, advancing past the NUL.
    /// With `permit_empty` false, a zero-length string is an error.
    fn read_string(data: &[u8], offset: &mut usize, permit_empty: bool) -> Result<String> {
        let rest = data.get(*offset..).ok_or(Error::UnexpectedEof {
            what: "cabinet string",
        })?;
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or(Error::UnexpectedEof {
                what: "cabinet string terminator",
            })?;
        if len == 0 && !permit_empty {
            return Err(Error::InvalidField {
                field: "empty cabinet string",
                value: 0,
            });
        }
        let s = String::from_utf8_lossy(&rest[..len]).into_owned();
        *offset += len + 1;
        Ok(s)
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
