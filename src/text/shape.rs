//! Shaping with rustybuzz: how wide a run is in one face.
//!
//! [`shape_width`] shapes a run with the face's default OpenType features
//! (so Khmer coeng clusters, ligatures and kerning apply) and sums the glyph
//! advances. Results are cached per [`FontSet`] by `(text, face, size)`.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use fontdb::{ID, Source};
use rustybuzz::UnicodeBuffer;

use crate::text::fonts::FontSet;
use crate::text::width::fallback_text_width;

/// The width cache is cleared when it would grow past this many entries.
const MAX_CACHED_WIDTHS: usize = 16_384;

/// A face's font file bytes, shared with the database when it holds them in
/// memory.
type FontBytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// Shaping caches, owned by a [`FontSet`].
#[derive(Default)]
pub(crate) struct ShapeCache {
    /// `(text, face, font_size.to_bits())` → width in px.
    widths: Mutex<HashMap<(String, ID, u32), f32>>,
    /// Font bytes and collection index per face, so files are read once.
    faces: Mutex<HashMap<ID, Option<(FontBytes, u32)>>>,
}

/// The advance width of `text` drawn with `face` at `font_size` px: the sum
/// of rustybuzz's `x_advance` over the shaped glyphs, scaled by
/// `font_size / units_per_em`. A face that cannot be read or parsed measures
/// with the calibrated fallback estimate.
pub(crate) fn shape_width(fonts: &FontSet, face: ID, text: &str, font_size: f32) -> f32 {
    if text.is_empty() || font_size <= 0.0 {
        return 0.0;
    }
    let cache = fonts.shape_cache();
    let key = (text.to_string(), face, font_size.to_bits());
    let hit = cache
        .widths
        .lock()
        .ok()
        .and_then(|map| map.get(&key).copied());
    if let Some(width) = hit {
        return width;
    }
    // Shape without holding a lock: loading the face reads the set's lazy
    // databases.
    let width = face_bytes(fonts, face)
        .and_then(|(bytes, index)| shape_units(bytes.as_ref().as_ref(), index, text))
        .map(|(advance, units_per_em)| advance as f32 * font_size / units_per_em as f32)
        .unwrap_or_else(|| fallback_text_width(text, font_size));
    if let Ok(mut map) = cache.widths.lock() {
        if map.len() >= MAX_CACHED_WIDTHS {
            map.clear();
        }
        map.insert(key, width);
    }
    width
}

/// Shape `text` with the face at `index` of `data`: the summed `x_advance`
/// in font units, and the face's units per em.
fn shape_units(data: &[u8], index: u32, text: &str) -> Option<(i64, i32)> {
    let face = rustybuzz::Face::from_slice(data, index)?;
    let units_per_em = face.units_per_em();
    if units_per_em <= 0 {
        return None;
    }
    let mut buffer = UnicodeBuffer::new();
    buffer.push_str(text);
    buffer.guess_segment_properties();
    let glyphs = rustybuzz::shape(&face, &[], buffer);
    let advance = glyphs
        .glyph_positions()
        .iter()
        .map(|pos| i64::from(pos.x_advance))
        .sum();
    Some((advance, units_per_em))
}

/// The face's bytes from the draw database, cached per face. In-memory
/// sources are shared, file sources are read once.
fn face_bytes(fonts: &FontSet, id: ID) -> Option<(FontBytes, u32)> {
    let faces = &fonts.shape_cache().faces;
    if let Some(hit) = faces.lock().ok().and_then(|map| map.get(&id).cloned()) {
        return hit;
    }
    let db = fonts.draw_db();
    let loaded = match db.face_source(id) {
        Some((Source::Binary(bytes), index)) => Some((bytes, index)),
        Some(_) => db.with_face_data(id, |data, index| {
            (Arc::new(data.to_vec()) as FontBytes, index)
        }),
        None => None,
    };
    if let Ok(mut map) = faces.lock() {
        map.insert(id, loaded.clone());
    }
    loaded
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::resolve::resolve_runs;
    use crate::text::test_support::{repo_path, test_font_set};

    const KHMER_FONT: &str = "assets/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf";

    /// rustybuzz on the font file itself, with no FontSet involved.
    fn direct_width(path: &str, text: &str, font_size: f32) -> f32 {
        let data = std::fs::read(repo_path(path)).unwrap();
        let face = rustybuzz::Face::from_slice(&data, 0).unwrap();
        let mut buffer = UnicodeBuffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        let glyphs = rustybuzz::shape(&face, &[], buffer);
        let units: i32 = glyphs.glyph_positions().iter().map(|p| p.x_advance).sum();
        units as f32 * font_size / face.units_per_em() as f32
    }

    fn khmer_face(text: &str) -> ID {
        let set = test_font_set();
        let runs = resolve_runs(&set, text, "sans-serif");
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0].family.as_deref(), Some("Noto Sans Khmer"));
        runs[0].face.unwrap()
    }

    #[test]
    fn measure_matches_direct_rustybuzz() {
        let set = test_font_set();
        for text in ["ប្រព័ន្ធ", "អ្នកប្រើប្រាស់", "ពាក្យសម្ងាត់ ត្រឹមត្រូវ"]
        {
            let face = khmer_face(text);
            for size in [12.0, 16.0, 21.5] {
                let expected = direct_width(KHMER_FONT, text, size);
                let shaped = shape_width(&set, face, text, size);
                assert!(
                    (shaped - expected).abs() < 0.01,
                    "{text} at {size}: {shaped} vs {expected}"
                );
                let measured =
                    crate::text::measure::measure_line(&set, text, size, "sans-serif", false);
                assert!(
                    (measured - expected).abs() < 0.01,
                    "{text} at {size}: {measured} vs {expected}"
                );
            }
        }
    }

    #[test]
    fn shape_width_is_cached_and_scales_with_size() {
        let set = test_font_set();
        let text = "ប្រព័ន្ធ";
        let face = khmer_face(text);
        let first = shape_width(&set, face, text, 16.0);
        assert!(first > 0.0);
        assert_eq!(
            shape_width(&set, face, text, 16.0).to_bits(),
            first.to_bits()
        );
        let double = shape_width(&set, face, text, 32.0);
        assert!((double - 2.0 * first).abs() < 0.001, "{double} vs {first}");
        assert_eq!(shape_width(&set, face, "", 16.0), 0.0);
        assert_eq!(shape_width(&set, face, text, 0.0), 0.0);
    }

    #[test]
    fn width_cache_is_cleared_past_its_limit() {
        // A set of its own, so other tests do not fill the same cache.
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_file(repo_path(KHMER_FONT))
            .build();
        let face = resolve_runs(&set, "ក", "Noto Sans Khmer")[0].face.unwrap();
        let cache = &set.shape_cache().widths;
        for n in 0..=MAX_CACHED_WIDTHS {
            shape_width(&set, face, "ក", 1.0 + n as f32 / 64.0);
            assert!(cache.lock().unwrap().len() <= MAX_CACHED_WIDTHS);
        }
        assert_eq!(
            cache.lock().unwrap().len(),
            1,
            "cleared, then the last entry"
        );
    }
}
