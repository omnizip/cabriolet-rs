//! PyO3 binding: the cabriolet readers as a native Python extension.
//! `import cabriolet_py` exposes `Cabinet` (CAB) and the other formats:
//! `Chm`, `Hlp`, `Lit`, `InstallShield`, plus KWAJ/SZDD/OAB helpers.
//! Every reader parses from bytes, lists entries, and extracts.

use cabriolet::cab::structures::CompressionMethod;
use cabriolet::chm::Chm;
use cabriolet::hlp::{Hlp, WinHelpVersion};
use cabriolet::installshield::{
    self, Compression as InstallShieldCompression, InstallShieldCabinet,
};
use cabriolet::lit::Lit;
use cabriolet::szdd::SzddFormat;
use cabriolet::Cabinet;
use cabriolet::{kwaj, oab, szdd};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyDict};
use std::path::Path;

/// A parsed cabinet wrapped for Python.
#[pyclass(name = "Cabinet")]
struct PyCabinet {
    inner: Cabinet,
}

#[pyfunction]
fn detect(data: &[u8]) -> Option<&'static str> {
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

fn method_name(method: CompressionMethod) -> &'static str {
    match method {
        CompressionMethod::None => "none",
        CompressionMethod::MsZip => "mszip",
        CompressionMethod::Quantum => "quantum",
        CompressionMethod::Lzx => "lzx",
        CompressionMethod::Unknown(_) => "unknown",
    }
}

fn error(err: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(err.to_string())
}

type LitFileRow = (String, Option<String>, Option<String>, u32, u64, u64);
type LitSectionRow = (usize, String, bool, bool, Option<u32>, u64, u64, u32);
type KwajRow = (String, u16, u16, Option<u32>, Option<String>);
type ExtractSummary = (usize, usize, Vec<(usize, String)>);

#[pymethods]
impl PyCabinet {
    /// Parse a cabinet from its bytes.
    #[staticmethod]
    fn parse(data: &[u8]) -> PyResult<PyCabinet> {
        Cabinet::parse(data.to_vec())
            .map(|inner| PyCabinet { inner })
            .map_err(error)
    }

    /// Every embedded cabinet in the data, in file order.
    #[staticmethod]
    fn search(data: &[u8]) -> Vec<PyCabinet> {
        Cabinet::search(data)
            .into_iter()
            .map(|inner| PyCabinet { inner })
            .collect()
    }

    /// Folder records as `(method, blocks, level)` tuples.
    fn folders(&self) -> Vec<(String, u16, u16)> {
        self.inner
            .folders
            .iter()
            .map(|f| (method_name(f.method).to_string(), f.data_blocks, f.level))
            .collect()
    }

    /// File records as `(name, size, folder_index)` tuples in
    /// declaration order.
    fn files(&self) -> Vec<(String, u32, u16)> {
        self.inner
            .files
            .iter()
            .map(|f| (f.name.clone(), f.size, f.folder_index))
            .collect()
    }

    /// Extract one file by record index.
    fn extract_file(&self, py: Python<'_>, index: usize) -> PyResult<Py<PyAny>> {
        let content = self.inner.extract_file(index).map_err(error)?;
        Ok(PyBytes::new(py, &content).into())
    }

    /// Extract one file by name, or `None` when absent.
    fn extract_by_name(&self, py: Python<'_>, name: &str) -> PyResult<Option<Py<PyAny>>> {
        match self.inner.files.iter().position(|f| f.name == name) {
            Some(index) => {
                let content = self.inner.extract_file(index).map_err(error)?;
                Ok(Some(PyBytes::new(py, &content).into()))
            }
            None => Ok(None),
        }
    }

    /// Link `next` onto the end of this cabinet (returns the merge).
    fn append(&self, other: &PyCabinet) -> PyResult<PyCabinet> {
        self.inner
            .clone()
            .append(other.inner.clone())
            .map(|inner| PyCabinet { inner })
            .map_err(error)
    }

    /// Link `prev` in front of this cabinet (returns the merge).
    fn prepend(&self, other: &PyCabinet) -> PyResult<PyCabinet> {
        self.inner
            .clone()
            .prepend(other.inner.clone())
            .map(|inner| PyCabinet { inner })
            .map_err(error)
    }
}

fn chunk_list(entries: &[cabriolet::chm::ChmFile]) -> Vec<(String, u64, u32, u64)> {
    entries
        .iter()
        .map(|f| (f.filename.clone(), f.length, f.section, f.offset))
        .collect()
}

/// A parsed CHM archive.
#[pyclass(name = "Chm")]
struct PyChm {
    inner: Chm,
}

#[pymethods]
impl PyChm {
    /// Parse a CHM (ITSF) archive from its bytes.
    #[staticmethod]
    fn parse(data: &[u8]) -> PyResult<PyChm> {
        Chm::parse(data.to_vec())
            .map(|inner| PyChm { inner })
            .map_err(error)
    }

    /// Regular directory entries as `(name, size, section, offset)` tuples.
    fn files(&self) -> Vec<(String, u64, u32, u64)> {
        chunk_list(&self.inner.files)
    }

    /// `::DataSpace/...` system entries as `(name, size, section, offset)`.
    fn system_files(&self) -> Vec<(String, u64, u32, u64)> {
        chunk_list(&self.inner.system_files)
    }

    /// Extract a file by directory name, or `None` when absent.
    fn extract(&self, py: Python<'_>, name: &str) -> PyResult<Option<Py<PyAny>>> {
        match self.inner.find(name) {
            Some(index) => {
                let content = self.inner.extract_file(index).map_err(error)?;
                Ok(Some(PyBytes::new(py, &content).into()))
            }
            None => Ok(None),
        }
    }

    /// Extract every regular file as `(name, bytes)` pairs.
    fn extract_all(&self, py: Python<'_>) -> PyResult<Vec<(String, Py<PyAny>)>> {
        let entries = self.inner.extract_all().map_err(error)?;
        Ok(entries
            .into_iter()
            .map(|(name, data)| (name, PyBytes::new(py, &data).into()))
            .collect())
    }
}

/// A parsed LIT (Microsoft Reader) archive.
#[pyclass(name = "Lit")]
struct PyLit {
    inner: Lit,
}

#[pymethods]
impl PyLit {
    /// Parse a LIT file from its bytes.
    #[staticmethod]
    fn parse(data: &[u8]) -> PyResult<PyLit> {
        Lit::parse(data.to_vec())
            .map(|inner| PyLit { inner })
            .map_err(error)
    }

    /// Directory files as
    /// `(internal_name, original_name, content_type, section, offset, size)`.
    fn files(&self, use_manifest: bool) -> Vec<LitFileRow> {
        self.inner
            .list_files(use_manifest)
            .into_iter()
            .map(|f| {
                (
                    f.internal_name,
                    f.original_name,
                    f.content_type,
                    f.section,
                    f.offset,
                    f.size,
                )
            })
            .collect()
    }

    /// Sections as `(id, name, encrypted, compressed, window_size,
    /// uncompressed_length, compressed_length, reset_interval)` tuples.
    fn sections(&self) -> Vec<LitSectionRow> {
        self.inner
            .sections
            .iter()
            .flatten()
            .map(|s| {
                (
                    s.id,
                    s.name.clone(),
                    s.encrypted,
                    s.compressed,
                    s.window_size,
                    s.uncompressed_length,
                    s.compressed_length,
                    s.reset_interval,
                )
            })
            .collect()
    }

    /// Manifest mappings as `(internal_name, original_name, content_type)`.
    fn manifest(&self) -> Vec<(String, String, String)> {
        self.inner
            .manifest
            .as_ref()
            .map(|m| {
                m.mappings
                    .iter()
                    .map(|e| {
                        (
                            e.internal_name.clone(),
                            e.original_name.clone(),
                            e.content_type.clone(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Extract a file by internal name.
    fn extract(&self, py: Python<'_>, name: &str) -> PyResult<Py<PyAny>> {
        let content = self.inner.extract_file(name).map_err(error)?;
        Ok(PyBytes::new(py, &content).into())
    }

    /// Decode a section's full stream.
    fn section_data(&self, py: Python<'_>, section_id: usize) -> PyResult<Py<PyAny>> {
        let content = self.inner.section_data(section_id).map_err(error)?;
        Ok(PyBytes::new(py, &content).into())
    }
}

/// A parsed HLP file (QuickHelp or WinHelp).
#[pyclass(name = "Hlp")]
struct PyHlp {
    inner: Hlp,
}

#[pymethods]
impl PyHlp {
    /// Parse an HLP file from its bytes.
    #[staticmethod]
    fn parse(data: &[u8]) -> PyResult<PyHlp> {
        Hlp::parse(data.to_vec())
            .map(|inner| PyHlp { inner })
            .map_err(error)
    }

    /// `quickhelp`, `winhelp3` or `winhelp4`.
    fn format_name(&self) -> &'static str {
        match &self.inner {
            Hlp::QuickHelp(_) => "quickhelp",
            Hlp::WinHelp(w) => match w.version {
                WinHelpVersion::V3 => "winhelp3",
                WinHelpVersion::V4 => "winhelp4",
            },
        }
    }

    /// WinHelp internal file entries as `(name, size)` (empty for QuickHelp).
    fn files(&self) -> Vec<(String, u32)> {
        match &self.inner {
            Hlp::WinHelp(w) => w
                .internal_files
                .iter()
                .map(|f| (f.filename.clone(), f.file_size))
                .collect(),
            Hlp::QuickHelp(_) => Vec::new(),
        }
    }

    /// Extract a WinHelp internal file by name, or `None`.
    fn extract(&self, py: Python<'_>, name: &str) -> PyResult<Option<Py<PyAny>>> {
        match &self.inner {
            Hlp::WinHelp(w) => Ok(w
                .extract_file(name)
                .map(|data| PyBytes::new(py, &data).into())),
            Hlp::QuickHelp(_) => Ok(None),
        }
    }

    /// Extract every WinHelp internal file as `(name, bytes)` pairs.
    fn extract_all(&self, py: Python<'_>) -> Vec<(String, Py<PyAny>)> {
        match &self.inner {
            Hlp::WinHelp(w) => w
                .extract_all()
                .into_iter()
                .map(|(name, data)| (name, PyBytes::new(py, &data).into()))
                .collect(),
            Hlp::QuickHelp(_) => Vec::new(),
        }
    }

    /// Number of QuickHelp topics (0 for WinHelp).
    fn topic_count(&self) -> usize {
        match &self.inner {
            Hlp::QuickHelp(q) => q.topics.len(),
            Hlp::WinHelp(_) => 0,
        }
    }

    /// Decompressed text of a QuickHelp topic.
    fn topic_text(&self, index: usize) -> PyResult<String> {
        match &self.inner {
            Hlp::QuickHelp(q) => q.extract_topic_text(index).map_err(error),
            Hlp::WinHelp(_) => Err(error("WinHelp files have no QuickHelp topics")),
        }
    }
}

/// KWAJ header fields as `(compression_name, data_offset, headers,
/// length, filename)`.
#[pyfunction]
fn kwaj_parse(data: &[u8]) -> PyResult<KwajRow> {
    let header = kwaj::parse(data).map_err(error)?;
    Ok((
        header.compression_name(),
        header.data_offset,
        header.headers,
        header.length,
        header.filename,
    ))
}

/// Decompress a KWAJ file.
#[pyfunction]
fn kwaj_extract(py: Python<'_>, data: &[u8]) -> PyResult<Py<PyAny>> {
    let (_, out) = kwaj::decompress(data).map_err(error)?;
    Ok(PyBytes::new(py, &out).into())
}

/// SZDD header fields as `(format, length, missing_char, data_offset)`.
#[pyfunction]
fn szdd_parse(data: &[u8]) -> PyResult<(String, u32, Option<u8>, usize)> {
    let header = szdd::parse(data).map_err(error)?;
    let format = match header.format {
        SzddFormat::Normal => "normal",
        SzddFormat::QBasic => "qbasic",
    };
    Ok((
        format.to_string(),
        header.length,
        header.missing_char,
        header.data_offset(),
    ))
}

/// Decompress an SZDD file.
#[pyfunction]
fn szdd_extract(py: Python<'_>, data: &[u8]) -> PyResult<Py<PyAny>> {
    let (_, out) = szdd::decompress(data).map_err(error)?;
    Ok(PyBytes::new(py, &out).into())
}

/// Decompress a full OAB patch.
#[pyfunction]
fn oab_decompress_full(py: Python<'_>, data: &[u8]) -> PyResult<Py<PyAny>> {
    let out = oab::decompress_full(data).map_err(error)?;
    Ok(PyBytes::new(py, &out).into())
}

/// Apply an incremental OAB patch to a base file.
#[pyfunction]
fn oab_decompress_incremental(py: Python<'_>, patch: &[u8], base: &[u8]) -> PyResult<Py<PyAny>> {
    let out = oab::decompress_incremental(patch, base).map_err(error)?;
    Ok(PyBytes::new(py, &out).into())
}

fn is_compression(value: Option<&str>) -> PyResult<Option<InstallShieldCompression>> {
    match value.filter(|text| !text.is_empty()) {
        None => Ok(None),
        Some(text) => InstallShieldCompression::coerce(text)
            .map(Some)
            .map_err(error),
    }
}

/// A parsed InstallShield cabinet-set header.
#[pyclass(name = "InstallShield")]
struct PyInstallShield {
    inner: InstallShieldCabinet,
}

#[pymethods]
impl PyInstallShield {
    /// Parse a header file (`data1.hdr`); volumes are read from the same
    /// directory during extraction.
    #[staticmethod]
    fn open(path: &str) -> PyResult<PyInstallShield> {
        installshield::parse_header_file(Path::new(path))
            .map(|inner| PyInstallShield { inner })
            .map_err(error)
    }

    /// Directory names.
    fn directories(&self) -> Vec<String> {
        self.inner.directories.clone()
    }

    /// Component names.
    fn components(&self) -> Vec<String> {
        self.inner
            .components
            .iter()
            .map(|c| c.name.clone())
            .collect()
    }

    /// File groups as `(name, first_file, last_file)` tuples.
    fn file_groups(&self) -> Vec<(String, i32, i32)> {
        self.inner
            .file_groups
            .iter()
            .map(|g| (g.name.clone(), g.first_file, g.last_file))
            .collect()
    }

    /// File descriptors as dicts.
    fn files(&self, py: Python<'_>) -> PyResult<Vec<Py<PyAny>>> {
        let mut out = Vec::with_capacity(self.inner.files.len());
        for file in &self.inner.files {
            let dict = PyDict::new(py);
            dict.set_item("index", file.index)?;
            dict.set_item("name", file.name.clone())?;
            dict.set_item("filename", file.filename.clone())?;
            dict.set_item("directory", file.directory.clone())?;
            dict.set_item("flags", file.flags)?;
            dict.set_item("flags_description", file.flags_description())?;
            dict.set_item("expanded_size", file.expanded_size)?;
            dict.set_item("compressed_size", file.compressed_size)?;
            dict.set_item("data_offset", file.data_offset)?;
            dict.set_item("volume", file.volume)?;
            dict.set_item("link_flags", file.link_flags)?;
            dict.set_item("compression", file.compression_name())?;
            out.push(dict.into_any().unbind());
        }
        Ok(out)
    }

    /// Number of volumes found next to the header.
    fn volume_count(&self) -> usize {
        self.inner.volume_count()
    }

    /// Extract one file (descriptor index) to `output_path`.
    #[pyo3(signature = (index, output_path, compression=None))]
    fn extract_file(
        &self,
        index: usize,
        output_path: &str,
        compression: Option<&str>,
    ) -> PyResult<u64> {
        let compression = is_compression(compression)?;
        self.inner
            .extract_file(index, Path::new(output_path), compression)
            .map_err(error)
    }

    /// Extract every valid file into `output_dir`; returns
    /// `(extracted, failed, [(file_index, message), ...])`.
    #[pyo3(signature = (output_dir, compression=None))]
    fn extract_all(&self, output_dir: &str, compression: Option<&str>) -> PyResult<ExtractSummary> {
        let compression = is_compression(compression)?;
        let stats = self
            .inner
            .extract_all(Path::new(output_dir), compression)
            .map_err(error)?;
        Ok((
            stats.extracted,
            stats.failed,
            stats
                .failures
                .into_iter()
                .map(|f| (f.file_index, f.error.to_string()))
                .collect(),
        ))
    }

    /// Verify one file (descriptor index) without writing to disk.
    #[pyo3(signature = (index, compression=None))]
    fn test_file(&self, index: usize, compression: Option<&str>) -> PyResult<u64> {
        let compression = is_compression(compression)?;
        self.inner.test_file(index, compression).map_err(error)
    }

    /// Verify every valid file; returns `(tested, failed, failures)`.
    fn test_all(&self) -> PyResult<ExtractSummary> {
        let stats = self.inner.test_all().map_err(error)?;
        Ok((
            stats.tested,
            stats.failed,
            stats
                .failures
                .into_iter()
                .map(|f| (f.file_index, f.error.to_string()))
                .collect(),
        ))
    }
}

/// cabriolet: Microsoft CAB (none/MSZIP/LZX/Quantum) reader.
#[pymodule]
fn cabriolet_py(m: &Bound<'_, PyModule>) -> PyResult<()> {
    module_impl(m)
}

/// The maturin-packaged module name (cabriolet._native).
#[pymodule]
fn _native(m: &Bound<'_, PyModule>) -> PyResult<()> {
    module_impl(m)
}

fn module_impl(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(detect, m)?)?;
    m.add_function(wrap_pyfunction!(kwaj_parse, m)?)?;
    m.add_function(wrap_pyfunction!(kwaj_extract, m)?)?;
    m.add_function(wrap_pyfunction!(szdd_parse, m)?)?;
    m.add_function(wrap_pyfunction!(szdd_extract, m)?)?;
    m.add_function(wrap_pyfunction!(oab_decompress_full, m)?)?;
    m.add_function(wrap_pyfunction!(oab_decompress_incremental, m)?)?;
    m.add_class::<PyCabinet>()?;
    m.add_class::<PyChm>()?;
    m.add_class::<PyLit>()?;
    m.add_class::<PyHlp>()?;
    m.add_class::<PyInstallShield>()?;
    Ok(())
}
