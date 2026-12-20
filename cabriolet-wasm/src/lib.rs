//! wasm-bindgen binding: the cabriolet readers for JS/TS.
//!
//! ```js
//! import init, { Cabinet, Chm, Lit, Hlp, InstallShieldHeader, detect } from "@omnizip/cabriolet";
//! await init();
//! const cab = Cabinet.parse(bytes);
//! for (const f of cab.files()) console.log(f.name, f.size);
//! const content = cab.extract(0);
//! ```

use cabriolet::cab::structures::CompressionMethod;
use cabriolet::chm::{Chm, ChmFile};
use cabriolet::hlp::{Hlp, WinHelpVersion};
use cabriolet::installshield::{self, InstallShieldCabinet};
use cabriolet::lit::Lit;
use cabriolet::szdd::SzddFormat;
use cabriolet::Cabinet;
use cabriolet::{kwaj, oab, szdd};
use wasm_bindgen::prelude::*;

fn js_error(err: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&err.to_string())
}

fn to_u32(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn method_name(method: CompressionMethod) -> &'static str {
    match method {
        CompressionMethod::None => "none",
        CompressionMethod::MsZip => "mszip",
        CompressionMethod::Quantum => "quantum",
        CompressionMethod::Lzx => "lzx",
        CompressionMethod::Unknown(_) => "unknown",
    }
}

/// Detect the archive format of `data` (e.g. `"cab"`), or `undefined`.
#[wasm_bindgen]
pub fn detect(data: &[u8]) -> Option<&'static str> {
    cabriolet::detect_bytes(data).map(|format| match format {
        cabriolet::Format::Cab => "cab",
        cabriolet::Format::Chm => "chm",
        cabriolet::Format::Hlp => "hlp",
        cabriolet::Format::Kwaj => "kwaj",
        cabriolet::Format::Szdd => "szdd",
        cabriolet::Format::Lit => "lit",
        cabriolet::Format::Oab => "oab",
        cabriolet::Format::InstallShield => "install_shield",
    })
}

/// One folder record.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmFolder {
    /// Compression method name (`none`/`mszip`/`quantum`/`lzx`/`unknown`).
    pub method: String,
    /// Number of data blocks.
    pub blocks: u16,
    /// Compression level bits.
    pub level: u16,
}

/// One file record.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmFile {
    /// File name as stored in the archive.
    pub name: String,
    /// Uncompressed size in bytes.
    pub size: u32,
    /// Raw folder index (continuation markers included).
    pub folder_index: u16,
}

/// A parsed cabinet.
#[wasm_bindgen(js_name = Cabinet)]
pub struct WasmCabinet {
    inner: Cabinet,
}

#[wasm_bindgen(js_class = "Cabinet")]
impl WasmCabinet {
    /// Parse a cabinet from its bytes.
    #[wasm_bindgen(constructor)]
    pub fn parse(data: &[u8]) -> Result<WasmCabinet, JsValue> {
        Cabinet::parse(data.to_vec())
            .map(|inner| WasmCabinet { inner })
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Every embedded cabinet in the data, in file order.
    #[wasm_bindgen(js_name = search)]
    pub fn search(data: &[u8]) -> Vec<WasmCabinet> {
        Cabinet::search(data)
            .into_iter()
            .map(|inner| WasmCabinet { inner })
            .collect()
    }

    /// Folder records in declaration order.
    pub fn folders(&self) -> Vec<WasmFolder> {
        self.inner
            .folders
            .iter()
            .map(|f| WasmFolder {
                method: method_name(f.method).to_string(),
                blocks: f.data_blocks,
                level: f.level,
            })
            .collect()
    }

    /// File records in declaration order.
    pub fn files(&self) -> Vec<WasmFile> {
        self.inner
            .files
            .iter()
            .map(|f| WasmFile {
                name: f.name.clone(),
                size: f.size,
                folder_index: f.folder_index,
            })
            .collect()
    }

    /// Extract one file by record index.
    pub fn extract(&self, index: usize) -> Result<Vec<u8>, JsValue> {
        self.inner
            .extract_file(index)
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Extract one file by name, or `undefined` when absent.
    pub fn extract_by_name(&self, name: &str) -> Result<Option<Vec<u8>>, JsValue> {
        match self.inner.files.iter().position(|f| f.name == name) {
            Some(index) => self
                .inner
                .extract_file(index)
                .map(Some)
                .map_err(|e| JsValue::from_str(&e.to_string())),
            None => Ok(None),
        }
    }

    /// Link `next` onto the end of this cabinet (returns the merge).
    pub fn append(self, other: &WasmCabinet) -> Result<WasmCabinet, JsValue> {
        self.inner
            .append(other.inner.clone())
            .map(|inner| WasmCabinet { inner })
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    /// Link `prev` in front of this cabinet (returns the merge).
    pub fn prepend(self, other: &WasmCabinet) -> Result<WasmCabinet, JsValue> {
        self.inner
            .prepend(other.inner.clone())
            .map(|inner| WasmCabinet { inner })
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }
}

// ---------------------------------------------------------------------------
// Other formats: CHM, LIT, HLP, KWAJ, SZDD, OAB, InstallShield header
// ---------------------------------------------------------------------------

/// A named byte payload returned by `extract_all`.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmNamedBytes {
    pub name: String,
    pub data: Vec<u8>,
}

/// One CHM directory entry.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmChmFile {
    pub filename: String,
    pub length: u32,
    pub section: u32,
    pub offset: u32,
}

fn chm_file(file: &ChmFile) -> WasmChmFile {
    WasmChmFile {
        filename: file.filename.clone(),
        length: to_u32(file.length),
        section: file.section,
        offset: to_u32(file.offset),
    }
}

/// A parsed CHM (ITSF) archive.
#[wasm_bindgen(js_name = Chm)]
pub struct WasmChm {
    inner: Chm,
}

#[wasm_bindgen(js_class = "Chm")]
impl WasmChm {
    /// Parse a CHM archive from its bytes.
    #[wasm_bindgen(constructor)]
    pub fn parse(data: &[u8]) -> Result<WasmChm, JsValue> {
        Chm::parse(data.to_vec())
            .map(|inner| WasmChm { inner })
            .map_err(js_error)
    }

    /// Regular directory entries.
    pub fn files(&self) -> Vec<WasmChmFile> {
        self.inner.files.iter().map(chm_file).collect()
    }

    /// `::DataSpace/...` system entries.
    pub fn system_files(&self) -> Vec<WasmChmFile> {
        self.inner.system_files.iter().map(chm_file).collect()
    }

    /// Extract a file by directory name, or `undefined` when absent.
    pub fn extract(&self, name: &str) -> Result<Option<Vec<u8>>, JsValue> {
        match self.inner.find(name) {
            Some(index) => self.inner.extract_file(index).map(Some).map_err(js_error),
            None => Ok(None),
        }
    }

    /// Extract every regular file.
    pub fn extract_all(&self) -> Result<Vec<WasmNamedBytes>, JsValue> {
        Ok(self
            .inner
            .extract_all()
            .map_err(js_error)?
            .into_iter()
            .map(|(name, data)| WasmNamedBytes { name, data })
            .collect())
    }
}

/// One LIT directory entry.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmLitFile {
    pub internal_name: String,
    pub original_name: Option<String>,
    pub content_type: Option<String>,
    pub section: u32,
    pub offset: u32,
    pub size: u32,
}

/// One LIT section.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmLitSection {
    pub id: usize,
    pub name: String,
    pub encrypted: bool,
    pub compressed: bool,
    pub window_size: Option<u32>,
    pub uncompressed_length: u32,
    pub compressed_length: u32,
    pub reset_interval: u32,
}

/// A parsed LIT (Microsoft Reader) archive.
#[wasm_bindgen(js_name = Lit)]
pub struct WasmLit {
    inner: Lit,
}

#[wasm_bindgen(js_class = "Lit")]
impl WasmLit {
    /// Parse a LIT file from its bytes.
    #[wasm_bindgen(constructor)]
    pub fn parse(data: &[u8]) -> Result<WasmLit, JsValue> {
        Lit::parse(data.to_vec())
            .map(|inner| WasmLit { inner })
            .map_err(js_error)
    }

    /// Directory files, optionally resolving manifest names.
    pub fn files(&self, use_manifest: bool) -> Vec<WasmLitFile> {
        self.inner
            .list_files(use_manifest)
            .into_iter()
            .map(|f| WasmLitFile {
                internal_name: f.internal_name,
                original_name: f.original_name,
                content_type: f.content_type,
                section: f.section,
                offset: to_u32(f.offset),
                size: to_u32(f.size),
            })
            .collect()
    }

    /// Transform sections.
    pub fn sections(&self) -> Vec<WasmLitSection> {
        self.inner
            .sections
            .iter()
            .flatten()
            .map(|s| WasmLitSection {
                id: s.id,
                name: s.name.clone(),
                encrypted: s.encrypted,
                compressed: s.compressed,
                window_size: s.window_size,
                uncompressed_length: to_u32(s.uncompressed_length),
                compressed_length: to_u32(s.compressed_length),
                reset_interval: s.reset_interval,
            })
            .collect()
    }

    /// Extract a file by internal name.
    pub fn extract(&self, name: &str) -> Result<Vec<u8>, JsValue> {
        self.inner.extract_file(name).map_err(js_error)
    }

    /// Decode a section's full stream.
    pub fn section_data(&self, section_id: usize) -> Result<Vec<u8>, JsValue> {
        self.inner.section_data(section_id).map_err(js_error)
    }
}

/// One WinHelp internal file entry.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmHlpFile {
    pub name: String,
    pub size: u32,
}

/// A parsed HLP file (QuickHelp or WinHelp).
#[wasm_bindgen(js_name = Hlp)]
pub struct WasmHlp {
    inner: Hlp,
}

#[wasm_bindgen(js_class = "Hlp")]
impl WasmHlp {
    /// Parse an HLP file from its bytes.
    #[wasm_bindgen(constructor)]
    pub fn parse(data: &[u8]) -> Result<WasmHlp, JsValue> {
        Hlp::parse(data.to_vec())
            .map(|inner| WasmHlp { inner })
            .map_err(js_error)
    }

    /// `quickhelp`, `winhelp3` or `winhelp4`.
    pub fn format_name(&self) -> String {
        match &self.inner {
            Hlp::QuickHelp(_) => "quickhelp".to_string(),
            Hlp::WinHelp(w) => match w.version {
                WinHelpVersion::V3 => "winhelp3".to_string(),
                WinHelpVersion::V4 => "winhelp4".to_string(),
            },
        }
    }

    /// WinHelp internal file entries (empty for QuickHelp).
    pub fn files(&self) -> Vec<WasmHlpFile> {
        match &self.inner {
            Hlp::WinHelp(w) => w
                .internal_files
                .iter()
                .map(|f| WasmHlpFile {
                    name: f.filename.clone(),
                    size: f.file_size,
                })
                .collect(),
            Hlp::QuickHelp(_) => Vec::new(),
        }
    }

    /// Extract a WinHelp internal file by name, or `undefined`.
    pub fn extract(&self, name: &str) -> Result<Option<Vec<u8>>, JsValue> {
        match &self.inner {
            Hlp::WinHelp(w) => Ok(w.extract_file(name)),
            Hlp::QuickHelp(_) => Ok(None),
        }
    }

    /// Extract every WinHelp internal file.
    pub fn extract_all(&self) -> Vec<WasmNamedBytes> {
        match &self.inner {
            Hlp::WinHelp(w) => w
                .extract_all()
                .into_iter()
                .map(|(name, data)| WasmNamedBytes { name, data })
                .collect(),
            Hlp::QuickHelp(_) => Vec::new(),
        }
    }

    /// Number of QuickHelp topics (0 for WinHelp).
    pub fn topic_count(&self) -> usize {
        match &self.inner {
            Hlp::QuickHelp(q) => q.topics.len(),
            Hlp::WinHelp(_) => 0,
        }
    }

    /// Decompressed text of a QuickHelp topic.
    pub fn topic_text(&self, index: usize) -> Result<String, JsValue> {
        match &self.inner {
            Hlp::QuickHelp(q) => q.extract_topic_text(index).map_err(js_error),
            Hlp::WinHelp(_) => Err(JsValue::from_str("WinHelp files have no QuickHelp topics")),
        }
    }
}

/// One InstallShield file descriptor.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmInstallShieldFile {
    pub index: usize,
    pub name: String,
    pub directory: String,
    pub filename: String,
    pub flags: u16,
    pub flags_description: String,
    pub expanded_size: u32,
    pub compressed_size: u32,
    pub data_offset: u32,
    pub volume: u16,
    pub link_flags: u8,
    pub compression: String,
}

/// One InstallShield file group.
#[wasm_bindgen(getter_with_clone)]
pub struct WasmInstallShieldGroup {
    pub name: String,
    pub first_file: i32,
    pub last_file: i32,
}

/// A parsed InstallShield cabinet-set header (`data1.hdr` bytes).
#[wasm_bindgen(js_name = InstallShieldHeader)]
pub struct WasmInstallShieldHeader {
    inner: InstallShieldCabinet,
}

#[wasm_bindgen(js_class = "InstallShieldHeader")]
impl WasmInstallShieldHeader {
    /// Parse header bytes (the header file, not a volume).
    #[wasm_bindgen(constructor)]
    pub fn parse(data: &[u8]) -> Result<WasmInstallShieldHeader, JsValue> {
        installshield::parse_header_data(data, None)
            .map(|inner| WasmInstallShieldHeader { inner })
            .map_err(js_error)
    }

    /// Header major version (5..19).
    pub fn major_version(&self) -> u32 {
        self.inner.major_version
    }

    /// Directory names.
    pub fn directories(&self) -> Vec<String> {
        self.inner.directories.clone()
    }

    /// Component names.
    pub fn components(&self) -> Vec<String> {
        self.inner
            .components
            .iter()
            .map(|c| c.name.clone())
            .collect()
    }

    /// File groups.
    pub fn file_groups(&self) -> Vec<WasmInstallShieldGroup> {
        self.inner
            .file_groups
            .iter()
            .map(|g| WasmInstallShieldGroup {
                name: g.name.clone(),
                first_file: g.first_file,
                last_file: g.last_file,
            })
            .collect()
    }

    /// File descriptors.
    pub fn files(&self) -> Vec<WasmInstallShieldFile> {
        self.inner
            .files
            .iter()
            .map(|f| WasmInstallShieldFile {
                index: f.index,
                name: f.name.clone(),
                directory: f.directory.clone(),
                filename: f.filename.clone(),
                flags: f.flags,
                flags_description: f.flags_description(),
                expanded_size: to_u32(f.expanded_size),
                compressed_size: to_u32(f.compressed_size),
                data_offset: to_u32(f.data_offset),
                volume: f.volume,
                link_flags: f.link_flags,
                compression: f.compression_name().to_string(),
            })
            .collect()
    }

    /// Total expanded size of all valid files.
    pub fn total_size(&self) -> u32 {
        to_u32(self.inner.total_size())
    }
}

/// Decompress a KWAJ file.
#[wasm_bindgen]
pub fn kwaj_extract(data: &[u8]) -> Result<Vec<u8>, JsValue> {
    kwaj::decompress(data).map(|(_, out)| out).map_err(js_error)
}

/// KWAJ compression name (`None`, `XOR`, `SZDD`, `LZH`, `MSZIP`).
#[wasm_bindgen]
pub fn kwaj_compression(data: &[u8]) -> Result<String, JsValue> {
    kwaj::parse(data)
        .map(|header| header.compression_name())
        .map_err(js_error)
}

/// Decompress an SZDD file.
#[wasm_bindgen]
pub fn szdd_extract(data: &[u8]) -> Result<Vec<u8>, JsValue> {
    szdd::decompress(data).map(|(_, out)| out).map_err(js_error)
}

/// SZDD format name (`normal` or `qbasic`).
#[wasm_bindgen]
pub fn szdd_format(data: &[u8]) -> Result<String, JsValue> {
    szdd::parse(data)
        .map(|header| match header.format {
            SzddFormat::Normal => "normal".to_string(),
            SzddFormat::QBasic => "qbasic".to_string(),
        })
        .map_err(js_error)
}

/// Decompress a full OAB patch.
#[wasm_bindgen]
pub fn oab_decompress_full(data: &[u8]) -> Result<Vec<u8>, JsValue> {
    oab::decompress_full(data).map_err(js_error)
}

/// Apply an incremental OAB patch to a base file.
#[wasm_bindgen]
pub fn oab_decompress_incremental(patch: &[u8], base: &[u8]) -> Result<Vec<u8>, JsValue> {
    oab::decompress_incremental(patch, base).map_err(js_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHM: &[u8] = include_bytes!("../../fixtures/bindings/imlib2.chm");
    const HLP: &[u8] = include_bytes!("../../fixtures/bindings/se.hlp");
    const KWAJ: &[u8] = include_bytes!("../../fixtures/bindings/f00.kwj");
    const KWAJ_OUT: &[u8] = include_bytes!("../../fixtures/bindings/f00.out");
    const SZDD: &[u8] = include_bytes!("../../fixtures/bindings/sample.szdd");
    const SZDD_OUT: &[u8] = include_bytes!("../../fixtures/bindings/sample.out");
    const OAB: &[u8] = include_bytes!("../../fixtures/bindings/test_simple.oab");
    const LIT: &[u8] = include_bytes!("../../fixtures/lit_lzx.lit");
    const LIT_RUBY: &[u8] = include_bytes!("../../fixtures/lit_ruby_compressor.lit");
    const IS_HEADER: &[u8] = include_bytes!("../../fixtures/installshield/v5_basic/data1.hdr");

    #[test]
    fn chm_binding_lists_and_extracts() {
        let chm = WasmChm::parse(CHM).expect("parse chm");
        let files = chm.files();
        assert!(!files.is_empty());
        let index = chm
            .extract("index.html")
            .expect("extract")
            .expect("present");
        assert_eq!(index.len(), 38719);
        assert_eq!(chm.extract_all().expect("extract all").len(), files.len());
        assert_eq!(
            chm.system_files()
                .iter()
                .filter(|f| f.filename.starts_with("::"))
                .count(),
            chm.system_files().len()
        );
    }

    #[test]
    fn lit_binding_lists_and_extracts() {
        let lit = WasmLit::parse(LIT).expect("parse lit");
        assert_eq!(lit.files(true).len(), 9);
        assert_eq!(
            lit.extract("/data/readme.txt").unwrap(),
            b"plain section-0 readme\n"
        );
        assert_eq!(lit.extract("/data/book/text").unwrap().len(), 74_000);
        let sections = lit.sections();
        assert!(sections
            .iter()
            .any(|s| s.name == "MSCompressed" && s.compressed));
        assert_eq!(lit.section_data(1).unwrap().len(), 74_000);
        let ruby_lit = WasmLit::parse(LIT_RUBY).expect("parse ruby lit");
        assert_eq!(ruby_lit.extract("sub/b.txt").unwrap(), b"second LIT file\n");
    }

    #[test]
    fn hlp_binding_lists_and_extracts() {
        let hlp = WasmHlp::parse(HLP).expect("parse hlp");
        assert_eq!(hlp.format_name(), "winhelp4");
        assert_eq!(hlp.files().len(), 9);
        assert!(hlp.extract("|SYSTEM").unwrap().is_some());
        assert_eq!(hlp.extract_all().len(), 9);
        assert_eq!(hlp.topic_count(), 0);
    }

    #[test]
    fn small_format_bindings_extract() {
        assert_eq!(kwaj_compression(KWAJ).unwrap(), "None");
        assert_eq!(kwaj_extract(KWAJ).unwrap(), KWAJ_OUT);
        assert_eq!(szdd_format(SZDD).unwrap(), "normal");
        assert_eq!(szdd_extract(SZDD).unwrap(), SZDD_OUT);
        assert_eq!(
            oab_decompress_full(OAB).unwrap(),
            b"Hello, World! This is a test file.\n"
        );
    }

    #[test]
    fn installshield_header_binding_lists() {
        let header = WasmInstallShieldHeader::parse(IS_HEADER).expect("parse header");
        assert_eq!(header.major_version(), 5);
        assert_eq!(header.directories(), vec!["Program Files".to_string()]);
        assert_eq!(
            header.components(),
            vec!["Core".to_string(), "Docs".to_string()]
        );
        assert_eq!(header.file_groups().len(), 2);
        assert_eq!(header.files().len(), 3);
        assert_eq!(header.total_size(), 72_006);
    }
}
