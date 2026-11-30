//! Python bindings for mermaidrs. The importable module is
//! `mermaidrs._mermaidrs`; the pure-Python package `mermaidrs` re-exports it.

use pyo3::prelude::*;

#[pymodule]
fn _mermaidrs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    Ok(())
}
