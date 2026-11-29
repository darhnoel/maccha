//! Font sets for unit tests: the committed fonts, no system or bundled faces,
//! so results do not depend on the machine.

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use crate::text::fonts::FontSet;

pub(crate) fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

/// `tests/fonts` plus `assets/fonts`, with `sans-serif` = Noto Sans. The same
/// set as `test_set()` in `tests/font_set_suite.rs`. Built once.
pub(crate) fn test_font_set() -> Arc<FontSet> {
    static SET: OnceLock<Arc<FontSet>> = OnceLock::new();
    Arc::clone(SET.get_or_init(|| {
        Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_font_dir(repo_path("tests/fonts"))
                .add_font_dir(repo_path("assets/fonts"))
                .sans_serif_family("Noto Sans")
                .build(),
        )
    }))
}
