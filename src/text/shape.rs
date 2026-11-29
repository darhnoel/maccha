//! Shaping with HarfRust, the shaper usvg draws with: how wide a run is in
//! one face.
//!
//! [`shape_width`] shapes a run with the face's default OpenType features
//! (so Khmer coeng clusters, ligatures and kerning apply) and sums the glyph
//! advances. Results are cached per [`FontSet`] by `(text, face, size)`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use fontdb::{ID, Source};

use crate::text::fonts::FontSet;
use crate::text::width::fallback_text_width;

/// The width cache is cleared when it would grow past this many entries.
const MAX_CACHED_WIDTHS: usize = 16_384;

/// A font file's bytes, shared by every face of the file and with the
/// database when it holds them in memory.
type FontBytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

/// Shaping caches, owned by a [`FontSet`].
#[derive(Default)]
pub(crate) struct ShapeCache {
    /// `(text, face, font_size.to_bits())` → width in px.
    widths: Mutex<HashMap<(String, ID, u32), f32>>,
    /// The bytes of each font file read from disk, by path, so a file is
    /// read once however many of its faces shape text. In-memory sources
    /// share the database's bytes and are not stored here.
    files: Mutex<HashMap<PathBuf, Option<FontBytes>>>,
}

/// The advance width of `text` drawn with `face` at `font_size` px: the sum
/// of HarfRust's `x_advance` over the shaped glyphs, scaled by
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
        .and_then(|(bytes, index)| shape_units(bytes, index, text))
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

/// Shape `text` left to right with the face at `index` of `bytes`, as usvg
/// shapes a left-to-right run: the summed `x_advance` in font units, and the
/// face's units per em.
fn shape_units(bytes: FontBytes, index: u32, text: &str) -> Option<(i64, i32)> {
    let font = harfrust::Font::new(bytes, index)?;
    let units_per_em = i32::from(font.units_per_em());
    if units_per_em <= 0 {
        return None;
    }
    let shaper = harfrust::ShaperFont::new(&font);
    let mut buffer = harfrust::Buffer::new();
    buffer.push_str(text);
    buffer.set_direction(harfrust::Direction::LeftToRight);
    buffer.guess_segment_properties();
    harfrust::shape(&shaper, &mut buffer, harfrust::ShapeOptions::new()).ok()?;
    let advance = buffer
        .glyph_positions()
        .iter()
        .map(|pos| i64::from(pos.x_advance))
        .sum();
    Some((advance, units_per_em))
}

/// The bytes of the file that holds `id` in the draw database, and the
/// face's index in it. `Binary` and `SharedFile` sources share their bytes;
/// a `File` source is read once per path.
fn face_bytes(fonts: &FontSet, id: ID) -> Option<(FontBytes, u32)> {
    let db = fonts.draw_db();
    let (source, index) = db.face_source(id)?;
    let path = match source {
        Source::Binary(bytes) | Source::SharedFile(_, bytes) => return Some((bytes, index)),
        Source::File(path) => path,
    };
    let files = &fonts.shape_cache().files;
    if let Some(hit) = files.lock().ok().and_then(|map| map.get(&path).cloned()) {
        return hit.map(|bytes| (bytes, index));
    }
    // Read without the lock. `with_face_data` hands over the whole file.
    let bytes = db.with_face_data(id, |data, _| Arc::new(data.to_vec()) as FontBytes);
    let bytes = match files.lock() {
        // Another thread may have read the file meanwhile; keep one copy.
        Ok(mut map) => map.entry(path).or_insert(bytes).clone(),
        Err(_) => bytes,
    };
    bytes.map(|bytes| (bytes, index))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::resolve::resolve_runs;
    use crate::text::test_support::{repo_path, test_font_set};

    const KHMER_FONT: &str = "assets/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf";
    const KHMER_BOLD_FONT: &str = "assets/fonts/NotoSansKhmer/NotoSansKhmer-Bold.ttf";

    /// HarfRust on the font file itself, with no FontSet involved.
    fn direct_width(path: &str, text: &str, font_size: f32) -> f32 {
        let data = std::fs::read(repo_path(path)).unwrap();
        let font = harfrust::Font::new(data, 0).unwrap();
        let shaper = harfrust::ShaperFont::new(&font);
        let mut buffer = harfrust::Buffer::new();
        buffer.push_str(text);
        buffer.guess_segment_properties();
        harfrust::shape(&shaper, &mut buffer, harfrust::ShapeOptions::new()).unwrap();
        let units: i32 = buffer.glyph_positions().iter().map(|p| p.x_advance).sum();
        units as f32 * font_size / font.units_per_em() as f32
    }

    fn khmer_face(text: &str) -> ID {
        let set = test_font_set();
        let runs = resolve_runs(&set, text, "sans-serif", 400);
        assert_eq!(runs.len(), 1, "{runs:?}");
        assert_eq!(runs[0].family.as_deref(), Some("Noto Sans Khmer"));
        runs[0].face.unwrap()
    }

    #[test]
    fn measure_matches_direct_harfrust() {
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
                    crate::text::measure::measure_line(&set, text, size, "sans-serif", 400, false);
                assert!(
                    (measured - expected).abs() < 0.01,
                    "{text} at {size}: {measured} vs {expected}"
                );
            }
        }
    }

    #[test]
    fn bold_khmer_measures_with_the_bold_face() {
        let set = test_font_set();
        let text = "ការបញ្ជាទិញ ២០២៤";
        for weight in [600, 700, 800] {
            let expected = direct_width(KHMER_BOLD_FONT, text, 14.0);
            let measured =
                crate::text::measure::measure_line(&set, text, 14.0, "sans-serif", weight, false);
            assert!(
                (measured - expected).abs() < 0.01,
                "weight {weight}: {measured} vs Bold {expected}"
            );
        }
        let regular = direct_width(KHMER_FONT, text, 14.0);
        assert!((direct_width(KHMER_BOLD_FONT, text, 14.0) - regular).abs() > 1.0);
    }

    #[test]
    fn normal_weight_khmer_measures_with_the_regular_face() {
        let set = test_font_set();
        let text = "ការបញ្ជាទិញ ២០២៤";
        for weight in [300, 400, 500] {
            let expected = direct_width(KHMER_FONT, text, 14.0);
            let measured =
                crate::text::measure::measure_line(&set, text, 14.0, "sans-serif", weight, false);
            assert!(
                (measured - expected).abs() < 0.01,
                "weight {weight}: {measured} vs Regular {expected}"
            );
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
    fn faces_of_one_file_share_one_copy_of_its_bytes() {
        let path = repo_path("tests/fonts/NotoSans/NotoSans-Regular.ttf");
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_file(&path)
            .add_font_file(&path)
            .build();
        let db = set.draw_db();
        let ids: Vec<ID> = db.faces().map(|face| face.id).collect();
        assert_eq!(ids.len(), 2);
        for &id in &ids {
            assert!(matches!(db.face_source(id), Some((Source::File(_), 0))));
        }
        let (a, _) = face_bytes(&set, ids[0]).unwrap();
        let (b, _) = face_bytes(&set, ids[1]).unwrap();
        assert!(Arc::ptr_eq(&a, &b), "one allocation for both faces");
        assert_eq!(set.shape_cache().files.lock().unwrap().len(), 1);
        assert!(shape_width(&set, ids[1], "ok", 16.0) > 0.0);
    }

    #[test]
    fn in_memory_faces_share_the_database_bytes() {
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_data(std::fs::read(repo_path(KHMER_FONT)).unwrap())
            .build();
        let db = set.draw_db();
        let face = db.faces().next().unwrap().id;
        let Some((Source::Binary(held), _)) = db.face_source(face) else {
            panic!("add_font_data gives a Binary source");
        };
        let (bytes, _) = face_bytes(&set, face).unwrap();
        assert!(Arc::ptr_eq(&bytes, &held), "no copy of in-memory bytes");
        assert!(set.shape_cache().files.lock().unwrap().is_empty());
    }

    #[test]
    fn width_cache_is_cleared_past_its_limit() {
        // A set of its own, so other tests do not fill the same cache.
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_file(repo_path(KHMER_FONT))
            .build();
        let face = resolve_runs(&set, "ក", "Noto Sans Khmer", 400)[0]
            .face
            .unwrap();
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
