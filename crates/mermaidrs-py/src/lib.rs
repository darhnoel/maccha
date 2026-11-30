//! Python bindings for mermaidrs. The importable module is
//! `mermaidrs._mermaidrs`; the pure-Python package `mermaidrs` re-exports it.
//!
//! Every native call releases the GIL and runs under `catch_unwind`, so a Rust
//! panic reaches Python as `RenderError` instead of aborting the interpreter.

mod errors;
mod fonts;
mod render;

use pyo3::prelude::*;
use pyo3::types::PyBytes;

use errors::Failure;
use fonts::OwnedFonts;
use render::{Request, Warnings};

/// `(system, files, dirs, data)`, as `mermaidrs._api._fonts_spec` builds it.
type FontsArg<'py> = (bool, Vec<String>, Vec<String>, Vec<Bound<'py, PyBytes>>);

fn request(
    src: &str,
    theme: Option<String>,
    config_json: Option<String>,
    fonts: Option<FontsArg<'_>>,
    strict_fonts: bool,
) -> Request {
    Request {
        src: src.to_owned(),
        theme,
        config_json,
        fonts: fonts.map(|(system, files, dirs, data)| OwnedFonts {
            system,
            files,
            dirs,
            data: data.iter().map(|blob| blob.as_bytes().to_vec()).collect(),
        }),
        strict_fonts,
    }
}

/// Release the GIL, run `f` guarded against panics, and map a failure to the
/// Python exception.
fn run<T: Send>(py: Python<'_>, f: impl FnOnce() -> Result<T, Failure> + Send) -> PyResult<T> {
    py.detach(|| render::guarded(f))
        .map_err(|failure| failure.into_py(py))
}

#[pyfunction]
#[pyo3(name = "_render_svg")]
fn render_svg(
    py: Python<'_>,
    src: &str,
    theme: Option<String>,
    config_json: Option<String>,
    fonts: Option<FontsArg<'_>>,
    strict_fonts: bool,
) -> PyResult<(String, Warnings)> {
    let req = request(src, theme, config_json, fonts, strict_fonts);
    run(py, move || render::svg(req))
}

#[pyfunction]
#[pyo3(name = "_render_png")]
#[allow(clippy::too_many_arguments)]
fn render_png<'py>(
    py: Python<'py>,
    src: &str,
    theme: Option<String>,
    config_json: Option<String>,
    fonts: Option<FontsArg<'_>>,
    strict_fonts: bool,
    scale: f32,
    background: Option<String>,
) -> PyResult<(Bound<'py, PyBytes>, Warnings)> {
    let req = request(src, theme, config_json, fonts, strict_fonts);
    let (bytes, warnings) = run(py, move || render::png(req, scale, background))?;
    Ok((PyBytes::new(py, &bytes), warnings))
}

/// Panics inside the guarded section, for the test that a panic becomes
/// `RenderError`. Compiled only with the `test-hooks` feature.
#[cfg(feature = "test-hooks")]
#[pyfunction]
fn _debug_panic(py: Python<'_>) -> PyResult<()> {
    run(py, || -> Result<(), Failure> { panic!("debug panic hook") })
}

/// How many font sets have been built since the process started (cache
/// misses). Compiled only with the `test-hooks` feature.
#[cfg(feature = "test-hooks")]
#[pyfunction]
fn _debug_fontset_builds() -> usize {
    fonts::builds()
}

#[pymodule]
fn _mermaidrs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("__version__", env!("CARGO_PKG_VERSION"))?;
    m.add_function(wrap_pyfunction!(render_svg, m)?)?;
    m.add_function(wrap_pyfunction!(render_png, m)?)?;
    #[cfg(feature = "test-hooks")]
    {
        m.add_function(wrap_pyfunction!(_debug_panic, m)?)?;
        m.add_function(wrap_pyfunction!(_debug_fontset_builds, m)?)?;
    }
    Ok(())
}
