//! wasm-bindgen binding: the cabriolet CAB reader for JS/TS.
//!
//! ```js
//! import init, { Cabinet, detect } from "cabriolet-wasm";
//! await init();
//! const cab = Cabinet.parse(bytes);
//! for (const f of cab.files()) console.log(f.name, f.size);
//! const content = cab.extract(0);
//! ```

use cabriolet::cab::structures::CompressionMethod;
use cabriolet::Cabinet;
use wasm_bindgen::prelude::*;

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

#[wasm_bindgen]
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
