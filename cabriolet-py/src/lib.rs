//! PyO3 binding: the cabriolet CAB reader as a native Python
//! extension. `import cabriolet_py` exposes the `Cabinet` class
//! mirroring the Rust API: parse, list folders/files, extract by
//! index or name, search for embedded cabinets, and link
//! multi-cabinet sets.

use cabriolet::cab::structures::CompressionMethod;
use cabriolet::Cabinet;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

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
    m.add_class::<PyCabinet>()?;
    Ok(())
}
