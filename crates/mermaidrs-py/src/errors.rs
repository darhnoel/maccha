//! What a native call can fail with, and how it becomes a Python exception.
//!
//! The exception classes live in `mermaidrs/_errors.py`, so Python code can
//! import them; this module builds instances of them.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

/// A failure that owns no Python objects, so it can cross out of the
/// GIL-released section.
#[derive(Debug)]
pub(crate) enum Failure {
    /// `mermaidrs._errors.MermaidSyntaxError`.
    Syntax {
        line: u32,
        col: u32,
        message: String,
    },
    /// `mermaidrs._errors.RenderError`.
    Render(String),
    /// A bad argument: `ValueError`.
    Value(String),
}

impl Failure {
    /// Map a renderer error. Only a parse error is a syntax error; strict-font
    /// failures (also reachable inside `ParseError`), PNG failures and anything
    /// a later release adds are render errors.
    pub(crate) fn from_error(err: &mermaidrs::Error) -> Self {
        use mermaidrs::ParseError;
        let Some((line, col)) = (match err {
            mermaidrs::Error::Parse(parse) => match parse {
                ParseError::UnknownParticipant { line, .. } => Some((*line, 0)),
                ParseError::UnclosedSubgraph { opened_at } => Some((*opened_at, 0)),
                ParseError::UnexpectedToken { line, col, .. }
                | ParseError::InvalidDirective { line, col, .. } => Some((*line, *col)),
                _ => None,
            },
            _ => None,
        }) else {
            return Self::Render(err.to_string());
        };
        Self::Syntax {
            line,
            col,
            message: err.to_string(),
        }
    }

    pub(crate) fn from_panic(payload: &(dyn std::any::Any + Send)) -> Self {
        let detail = payload
            .downcast_ref::<&str>()
            .map(|s| (*s).to_string())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown cause".to_string());
        Self::Render(format!("internal panic (a bug in mermaidrs): {detail}"))
    }

    pub(crate) fn into_py(self, py: Python<'_>) -> PyErr {
        match self {
            Self::Value(message) => PyValueError::new_err(message),
            Self::Render(message) => instantiate(py, "RenderError", (message,)),
            Self::Syntax { line, col, message } => {
                instantiate(py, "MermaidSyntaxError", (line, col, message))
            }
        }
    }
}

fn instantiate<'py>(py: Python<'py>, class: &str, args: impl pyo3::call::PyCallArgs<'py>) -> PyErr {
    let built = py
        .import("mermaidrs._errors")
        .and_then(|module| module.getattr(class))
        .and_then(|class| class.call1(args))
        .map(PyErr::from_value);
    match built {
        Ok(err) | Err(err) => err,
    }
}
