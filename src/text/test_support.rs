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

/// `source` parsed and laid out with the modern theme and default config,
/// measuring with [`test_font_set`]: what `render_with_options` lays out.
pub(crate) fn layout_with_test_fonts(source: &str) -> crate::layout::Layout {
    let (layout, _) = crate::text::scope::with_font_set(test_font_set(), || {
        let parsed = crate::parser::parse_mermaid(source).expect("the source parses");
        crate::layout::compute_layout(
            &parsed.graph,
            &crate::Theme::modern(),
            &crate::LayoutConfig::default(),
        )
    });
    layout
}

/// The i18n fixture at `tests/i18n/fixtures/{rel}`.
pub(crate) fn i18n_fixture(rel: &str) -> String {
    std::fs::read_to_string(repo_path(&format!("tests/i18n/fixtures/{rel}")))
        .unwrap_or_else(|err| panic!("{rel}: {err}"))
}
