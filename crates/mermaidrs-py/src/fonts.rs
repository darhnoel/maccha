//! Build the `FontSet` a `Fonts(...)` argument describes.

use std::sync::Arc;

use mermaidrs::text::FontSet;

/// A font spec that owns its bytes, so it can move into the GIL-released section.
pub(crate) struct OwnedFonts {
    pub(crate) system: bool,
    pub(crate) files: Vec<String>,
    pub(crate) dirs: Vec<String>,
    pub(crate) data: Vec<Vec<u8>>,
}

impl OwnedFonts {
    /// The set to render with. `None`, and a spec that asks for nothing beyond
    /// the defaults, share the process-wide default set (and its on-disk face
    /// cache); anything else builds a set. The bundled font stays on.
    pub(crate) fn into_set(fonts: Option<Self>) -> Arc<FontSet> {
        let Some(spec) = fonts else {
            return FontSet::default_set();
        };
        if spec.system && spec.files.is_empty() && spec.dirs.is_empty() && spec.data.is_empty() {
            return FontSet::default_set();
        }
        let mut builder = FontSet::builder().system_fonts(spec.system);
        for dir in &spec.dirs {
            builder = builder.add_font_dir(dir);
        }
        for file in &spec.files {
            builder = builder.add_font_file(file);
        }
        for data in spec.data {
            builder = builder.add_font_data(data);
        }
        Arc::new(builder.build())
    }
}
