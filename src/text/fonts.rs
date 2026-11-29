//! Font sets: the faces a render measures and draws text with.
//!
//! A [`FontSet`] keeps two fontdb databases over the same faces:
//!
//! * the measure database keeps fontdb's default generic families;
//! * the draw database repairs missing `sans-serif`/`serif` generics the way
//!   the vector scene always has, so labels resolve on minimal installations.
//!
//! The legacy ASCII measurer ([`FontSet::legacy_measure_ascii`]) is the
//! measurer the crate has always used. It never sees bundled faces, and the
//! default set keeps its on-disk face cache and lazy system font load, so
//! ASCII measurements are bit-for-bit what they were before font sets.

use fontdb::{Database, Family, ID, Query, Source, Stretch, Style, Weight};
use once_cell::sync::Lazy;
use std::collections::HashMap;
use std::fmt;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use ttf_parser::{Face, GlyphId};

use crate::text::resolve::ResolveCache;
use crate::text::shape::ShapeCache;
use crate::text::unicode_width::{Cluster, consume_cluster, is_cjk_wide_char};

/// The faces embedded by the `bundled-fonts` feature (Noto Sans Khmer, OFL).
#[cfg(feature = "bundled-fonts")]
const BUNDLED_FONTS: &[&[u8]] = &[
    include_bytes!("../../assets/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf"),
    include_bytes!("../../assets/fonts/NotoSansKhmer/NotoSansKhmer-Bold.ttf"),
];
#[cfg(not(feature = "bundled-fonts"))]
const BUNDLED_FONTS: &[&[u8]] = &[];

const FONT_CACHE_VERSION: &str = "v2-font-family-case";

/// Fallbacks for an unresolvable `sans-serif`/`serif` in the draw database.
const GENERIC_FALLBACKS: [&str; 6] = [
    "Arial",
    "Helvetica",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
    "Adwaita Sans",
];

static DEFAULT_SET: Lazy<Arc<FontSet>> = Lazy::new(|| {
    let builder = FontSetBuilder::new();
    Arc::new(builder.into_set(true))
});

/// The fonts used to measure and draw text.
///
/// Build one with [`FontSet::builder`] and pass it in
/// `RenderOptions::with_fonts`, or use [`FontSet::default_set`]: system fonts
/// plus the bundled fonts.
pub struct FontSet {
    /// User and bundled faces, loaded when the set is built.
    base: Database,
    /// Ids of the bundled faces; they keep their ids in every derived database.
    bundled: Vec<ID>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    system_fonts: bool,
    /// `base` plus system fonts; fontdb's default generic families.
    measure: OnceLock<Database>,
    /// `measure` with `sans-serif`/`serif` repaired.
    draw: OnceLock<Arc<Database>>,
    /// `measure` without the bundled faces, for the legacy measurer.
    legacy: OnceLock<Database>,
    measurer: Mutex<TextMeasurer>,
    /// Per-grapheme font resolution results (`text::resolve`).
    resolve_cache: ResolveCache,
    /// Shaped run widths and face bytes (`text::shape`).
    shape_cache: ShapeCache,
}

impl fmt::Debug for FontSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let faces = self.measure.get().map_or(self.base.len(), Database::len);
        f.debug_struct("FontSet")
            .field("faces", &faces)
            .finish_non_exhaustive()
    }
}

impl FontSet {
    /// Start a set with system fonts on and bundled fonts as the
    /// `bundled-fonts` feature says.
    pub fn builder() -> FontSetBuilder {
        FontSetBuilder::new()
    }

    /// The process-wide default: system fonts plus the bundled fonts.
    ///
    /// Built once. System fonts load on first need, and measured faces are
    /// cached on disk under `$XDG_CACHE_HOME/mmdr/font-cache` (or
    /// `~/.cache/mmdr/font-cache`).
    pub fn default_set() -> Arc<FontSet> {
        Arc::clone(&DEFAULT_SET)
    }

    /// Every family name in the set, sorted and deduplicated.
    pub fn families(&self) -> Vec<String> {
        let mut names: Vec<String> = self
            .measure_db()
            .faces()
            .flat_map(|face| face.families.iter().map(|(name, _)| name.clone()))
            .collect();
        names.sort();
        names.dedup();
        names
    }

    /// All faces, with fontdb's default generic families. Loads system fonts.
    pub(crate) fn measure_db(&self) -> &Database {
        self.measure.get_or_init(|| {
            #[allow(unused_mut)]
            let mut db = self.base.clone();
            #[cfg(not(target_arch = "wasm32"))]
            if self.system_fonts {
                db.load_system_fonts();
            }
            db
        })
    }

    /// All faces, with `sans-serif`/`serif` repaired. Loads system fonts.
    pub(crate) fn draw_db(&self) -> Arc<Database> {
        Arc::clone(self.draw.get_or_init(|| {
            let mut db = self.measure_db().clone();
            repair_generic_families(&mut db, |id| self.is_bundled(id));
            Arc::new(db)
        }))
    }

    /// Whether `id` (from either database) is a bundled face.
    pub(crate) fn is_bundled(&self, id: ID) -> bool {
        self.bundled.contains(&id)
    }

    pub(crate) fn resolve_cache(&self) -> &ResolveCache {
        &self.resolve_cache
    }

    pub(crate) fn shape_cache(&self) -> &ShapeCache {
        &self.shape_cache
    }

    /// The crate's original measurer, keyed per set: the first face matching
    /// `font_family` and its ASCII advance table.
    pub(crate) fn legacy_measure_ascii(
        &self,
        text: &str,
        font_size: f32,
        font_family: &str,
    ) -> Option<f32> {
        let mut measurer = self.measurer.lock().ok()?;
        measurer.measure(text, font_size, font_family, || self.legacy_db())
    }

    fn legacy_db(&self) -> &Database {
        self.legacy.get_or_init(|| {
            let mut db = self.measure_db().clone();
            for &id in &self.bundled {
                db.remove_face(id);
            }
            db
        })
    }
}

/// Builds a [`FontSet`]. Fonts load when [`FontSetBuilder::build`] runs.
pub struct FontSetBuilder {
    db: Database,
    system_fonts: bool,
    bundled_fonts: bool,
    sans_serif: Option<String>,
}

impl fmt::Debug for FontSetBuilder {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontSetBuilder")
            .field("added_faces", &self.db.len())
            .field("system_fonts", &self.system_fonts)
            .field("bundled_fonts", &self.bundled_fonts)
            .field("sans_serif", &self.sans_serif)
            .finish()
    }
}

impl FontSetBuilder {
    fn new() -> Self {
        Self {
            db: Database::new(),
            system_fonts: true,
            bundled_fonts: cfg!(feature = "bundled-fonts"),
            sans_serif: None,
        }
    }

    /// Include the fonts installed on the system (default `true`). No effect
    /// on wasm32, which has no system fonts.
    pub fn system_fonts(mut self, enabled: bool) -> Self {
        self.system_fonts = enabled;
        self
    }

    /// Include the fonts embedded by the `bundled-fonts` feature (default:
    /// whether that feature is on). No effect without the feature.
    pub fn bundled_fonts(mut self, enabled: bool) -> Self {
        self.bundled_fonts = enabled;
        self
    }

    /// Add every `.ttf`, `.otf`, `.ttc` and `.otc` font under `dir`,
    /// recursively. Unreadable files are skipped.
    pub fn add_font_dir(mut self, dir: impl AsRef<Path>) -> Self {
        self.db.load_fonts_dir(dir);
        self
    }

    /// Add one font file. A file that cannot be read is skipped.
    pub fn add_font_file(mut self, path: impl AsRef<Path>) -> Self {
        let _ = self.db.load_font_file(path);
        self
    }

    /// Add a font, or every face of a collection, from its bytes.
    pub fn add_font_data(mut self, data: Vec<u8>) -> Self {
        self.db.load_font_data(data);
        self
    }

    /// The family that `sans-serif` names, for measuring and drawing.
    pub fn sans_serif_family(mut self, family: impl Into<String>) -> Self {
        self.sans_serif = Some(family.into());
        self
    }

    /// Add a face record directly, e.g. one renamed to a placeholder family.
    #[cfg(test)]
    pub(crate) fn add_face_info(mut self, info: fontdb::FaceInfo) -> Self {
        self.db.push_face_info(info);
        self
    }

    /// Load every font now and build the set. Builder sets do not use the
    /// on-disk face cache.
    pub fn build(self) -> FontSet {
        let set = self.into_set(false);
        set.draw_db();
        set
    }

    fn into_set(self, use_disk_cache: bool) -> FontSet {
        let mut db = self.db;
        let mut bundled = Vec::new();
        if self.bundled_fonts {
            for &bytes in BUNDLED_FONTS {
                bundled.extend(db.load_font_source(Source::Binary(Arc::new(bytes))));
            }
        }
        if let Some(family) = self.sans_serif {
            db.set_sans_serif_family(family);
        }
        FontSet {
            base: db,
            bundled,
            system_fonts: self.system_fonts,
            measure: OnceLock::new(),
            draw: OnceLock::new(),
            legacy: OnceLock::new(),
            measurer: Mutex::new(TextMeasurer::new(use_disk_cache)),
            resolve_cache: ResolveCache::default(),
            shape_cache: ShapeCache::default(),
        }
    }
}

/// `.LastResort` (macOS) draws a box for every codepoint, so it never counts
/// as a resolved font.
pub(crate) fn is_placeholder_family(name: &str) -> bool {
    let name = name.strip_prefix('.').unwrap_or(name);
    name.eq_ignore_ascii_case("LastResort")
}

/// Minimal Linux installations can have fonts but no fontconfig aliases,
/// leaving fontdb's default Arial/Times New Roman families unresolved. Point
/// unresolvable `sans-serif`/`serif` at a common sans face, else at the first
/// non-monospace face that is neither bundled nor a placeholder.
fn repair_generic_families(db: &mut Database, is_bundled: impl Fn(ID) -> bool) {
    let resolves = |db: &Database, family: Family<'_>| {
        db.query(&Query {
            families: &[family],
            ..Default::default()
        })
        .is_some()
    };
    let usable = |face: &&fontdb::FaceInfo| {
        !is_bundled(face.id)
            && !face
                .families
                .iter()
                .any(|(name, _)| is_placeholder_family(name))
    };
    let fallback = GENERIC_FALLBACKS
        .into_iter()
        .find(|name| resolves(db, Family::Name(name)))
        .map(str::to_owned)
        .or_else(|| {
            db.faces()
                .filter(usable)
                .find(|face| !face.monospaced)
                .or_else(|| db.faces().find(usable))
                .and_then(|face| face.families.first())
                .map(|(name, _)| name.clone())
        });
    let Some(fallback) = fallback else {
        return;
    };
    if !resolves(db, Family::SansSerif) {
        db.set_sans_serif_family(fallback.clone());
    }
    if !resolves(db, Family::Serif) {
        db.set_serif_family(fallback);
    }
}

struct TextMeasurer {
    use_disk_cache: bool,
    cache: HashMap<String, Option<FontFace>>,
}

impl TextMeasurer {
    fn new(use_disk_cache: bool) -> Self {
        Self {
            use_disk_cache,
            cache: HashMap::new(),
        }
    }

    fn measure<'db>(
        &mut self,
        text: &str,
        font_size: f32,
        font_family: &str,
        db: impl FnOnce() -> &'db Database,
    ) -> Option<f32> {
        let family_key = normalize_family_key(font_family);
        let face = if self.cache.contains_key(&family_key) {
            self.cache
                .get_mut(&family_key)
                .and_then(|face| face.as_mut())
        } else {
            let face = self.load_face(font_family, db);
            self.cache.insert(family_key.clone(), face);
            self.cache
                .get_mut(&family_key)
                .and_then(|face| face.as_mut())
        }?;
        let normalized = text.replace('\t', "    ");
        face.measure_width(&normalized, font_size)
    }

    /// `db` is only called on a disk-cache miss: for the default set it
    /// triggers the lazy system font load.
    fn load_face<'db>(
        &self,
        font_family: &str,
        db: impl FnOnce() -> &'db Database,
    ) -> Option<FontFace> {
        let family_key = normalize_family_key(font_family);
        if self.use_disk_cache
            && let Some(face) = disk_cache::load(&family_key)
        {
            return Some(face);
        }
        let db = db();
        #[derive(Clone, Copy)]
        enum FamilyToken {
            Generic(fontdb::Family<'static>),
            Name(usize),
        }

        let mut names: Vec<String> = Vec::new();
        let mut order: Vec<FamilyToken> = Vec::new();
        for part in font_family.split(',') {
            let raw = part.trim().trim_matches('"').trim_matches('\'');
            if raw.is_empty() {
                continue;
            }
            match generic_family(raw) {
                Some(family) => order.push(FamilyToken::Generic(family)),
                None => {
                    let idx = names.len();
                    names.push(canonical_family_name(db, raw).unwrap_or_else(|| raw.to_string()));
                    order.push(FamilyToken::Name(idx));
                }
            }
        }
        if order.is_empty() {
            order.push(FamilyToken::Generic(Family::SansSerif));
        }

        let mut families: Vec<Family<'_>> = Vec::with_capacity(order.len());
        for token in order {
            match token {
                FamilyToken::Generic(family) => families.push(family),
                FamilyToken::Name(idx) => families.push(Family::Name(names[idx].as_str())),
            }
        }

        let query = Query {
            families: &families,
            weight: Weight::NORMAL,
            stretch: Stretch::Normal,
            style: Style::Normal,
        };
        let id = db.query(&query)?;
        let use_disk_cache = self.use_disk_cache;
        let mut loaded: Option<FontFace> = None;
        db.with_face_data(id, |data, index| {
            let bytes = data.to_vec();
            if let Ok(face) = Face::parse(&bytes, index) {
                let units_per_em = face.units_per_em().max(1);
                if use_disk_cache {
                    disk_cache::store(&family_key, &bytes, index);
                }
                loaded = Some(FontFace::new(bytes, index, units_per_em));
            }
        });
        loaded
    }
}

struct FontFace {
    data: Vec<u8>,
    index: u32,
    units_per_em: u16,
    ascii_advances: Option<[u16; 128]>,
    glyph_cache: HashMap<char, Option<u16>>,
    advance_cache: HashMap<u16, u16>,
}

impl FontFace {
    fn new(data: Vec<u8>, index: u32, units_per_em: u16) -> Self {
        let ascii_advances = Face::parse(&data, index).ok().map(|parsed| {
            let mut advances = [0u16; 128];
            for byte in 0u8..=127 {
                let ch = byte as char;
                if let Some(glyph_id) = parsed.glyph_index(ch) {
                    advances[byte as usize] = parsed.glyph_hor_advance(glyph_id).unwrap_or(0);
                }
            }
            advances
        });
        Self {
            data,
            index,
            units_per_em,
            ascii_advances,
            glyph_cache: HashMap::new(),
            advance_cache: HashMap::new(),
        }
    }

    fn measure_width(&mut self, text: &str, font_size: f32) -> Option<f32> {
        let scale = font_size / self.units_per_em as f32;
        let fallback = font_size * 0.56;

        if text.is_ascii()
            && let Some(advances) = &self.ascii_advances
        {
            let mut width = 0.0f32;
            for byte in text.as_bytes() {
                if *byte == b'\n' {
                    continue;
                }
                let advance = advances[*byte as usize];
                if advance == 0 {
                    width += fallback;
                } else {
                    width += advance as f32 * scale;
                }
            }
            return Some(width.max(0.0));
        }

        let face = Face::parse(&self.data, self.index).ok()?;
        let scale = font_size / self.units_per_em as f32;
        let mut width = 0.0f32;
        let chars: Vec<char> = text.chars().collect();
        let mut idx = 0usize;

        while idx < chars.len() {
            let ch = chars[idx];
            if ch == '\n' {
                idx += 1;
                continue;
            }

            // Mirror fallback_text_width grapheme-cluster handling so both
            // measurement paths agree on widths for CJK ideographs, kana,
            // hangul, fullwidth chars, and emoji sequences. The OS will
            // render these via system font fallback (e.g. PingFang on iOS)
            // at roughly 1em even when the loaded face has no glyph for
            // them — using 0.56em here under-measures CJK by ~44%.
            if let Some((kind, new_idx)) = consume_cluster(&chars, idx) {
                width += match kind {
                    Cluster::Wide => font_size,
                    Cluster::ZeroWidth => 0.0,
                };
                idx = new_idx;
                continue;
            }

            let glyph = if let Some(cached) = self.glyph_cache.get(&ch) {
                *cached
            } else {
                let glyph = face.glyph_index(ch).map(|id| id.0);
                self.glyph_cache.insert(ch, glyph);
                glyph
            };

            if let Some(glyph_id) = glyph {
                let advance = if let Some(value) = self.advance_cache.get(&glyph_id) {
                    *value
                } else {
                    let value = face.glyph_hor_advance(GlyphId(glyph_id)).unwrap_or(0);
                    self.advance_cache.insert(glyph_id, value);
                    value
                };
                width += advance as f32 * scale;
            } else if is_cjk_wide_char(ch) {
                width += font_size;
            } else {
                width += fallback;
            }
            idx += 1;
        }

        Some(width.max(0.0))
    }
}

/// The generic family a CSS keyword in a `font-family` list names, if any.
pub(crate) fn generic_family(name: &str) -> Option<Family<'static>> {
    Some(match name.to_ascii_lowercase().as_str() {
        "serif" => Family::Serif,
        "sans-serif" | "system-ui" | "-apple-system" | "ui-sans-serif" => Family::SansSerif,
        "monospace" | "ui-monospace" => Family::Monospace,
        "cursive" => Family::Cursive,
        "fantasy" => Family::Fantasy,
        _ => return None,
    })
}

/// The database's spelling of `raw`, matched case-insensitively.
pub(crate) fn canonical_family_name(db: &Database, raw: &str) -> Option<String> {
    db.faces()
        .flat_map(|face| face.families.iter().map(|(family, _)| family))
        .find(|family| family.eq_ignore_ascii_case(raw))
        .cloned()
}

fn normalize_family_key(font_family: &str) -> String {
    let trimmed = font_family.trim();
    let family = if trimmed.is_empty() {
        "sans-serif"
    } else {
        trimmed
    };
    format!("{FONT_CACHE_VERSION}:{family}")
}

/// The default set's on-disk face cache, one file per family key.
#[cfg(not(target_arch = "wasm32"))]
mod disk_cache {
    use super::FontFace;
    use std::fs;
    use std::hash::{Hash, Hasher};
    use std::path::PathBuf;
    use ttf_parser::Face;

    fn cache_paths(family_key: &str) -> Option<(PathBuf, PathBuf)> {
        let base = std::env::var_os("XDG_CACHE_HOME")
            .map(PathBuf::from)
            .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))?;
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        family_key.hash(&mut hasher);
        let hash = hasher.finish();
        let dir = base.join("mmdr").join("font-cache");
        let font_path = dir.join(format!("{hash:x}.font"));
        let meta_path = dir.join(format!("{hash:x}.meta"));
        Some((font_path, meta_path))
    }

    pub(super) fn load(family_key: &str) -> Option<FontFace> {
        let (font_path, meta_path) = cache_paths(family_key)?;
        if !font_path.exists() || !meta_path.exists() {
            return None;
        }
        let bytes = fs::read(font_path).ok()?;
        let index: u32 = fs::read_to_string(meta_path).ok()?.trim().parse().ok()?;
        let face = Face::parse(&bytes, index).ok()?;
        let units_per_em = face.units_per_em().max(1);
        Some(FontFace::new(bytes, index, units_per_em))
    }

    pub(super) fn store(family_key: &str, bytes: &[u8], index: u32) {
        if let Some((font_path, meta_path)) = cache_paths(family_key)
            && !font_path.exists()
        {
            if let Some(parent) = font_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let _ = fs::write(&font_path, bytes);
            let _ = fs::write(&meta_path, index.to_string());
        }
    }
}

/// wasm32 has no disk cache.
#[cfg(target_arch = "wasm32")]
mod disk_cache {
    use super::FontFace;

    pub(super) fn load(_family_key: &str) -> Option<FontFace> {
        None
    }

    pub(super) fn store(_family_key: &str, _bytes: &[u8], _index: u32) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use fontdb::{FaceInfo, Language};

    fn push_family(db: &mut Database, family: &str) {
        db.push_face_info(FaceInfo {
            id: ID::dummy(),
            source: Source::Binary(Arc::new(Vec::<u8>::new())),
            index: 0,
            families: vec![(family.to_string(), Language::English_UnitedStates)],
            post_script_name: family.replace(' ', ""),
            style: Style::Normal,
            weight: Weight::NORMAL,
            stretch: Stretch::Normal,
            monospaced: false,
        });
    }

    fn repo_path(rel: &str) -> std::path::PathBuf {
        std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
    }

    #[test]
    fn canonical_family_name_matches_case_insensitively() {
        let mut db = Database::new();
        push_family(&mut db, "Trebuchet MS");

        assert_eq!(
            canonical_family_name(&db, "trebuchet ms").as_deref(),
            Some("Trebuchet MS")
        );
    }

    #[test]
    fn normalize_family_key_uses_versioned_cache_namespace() {
        assert_eq!(
            normalize_family_key("trebuchet ms"),
            "v2-font-family-case:trebuchet ms"
        );
    }

    #[test]
    fn placeholder_families_are_recognised() {
        for name in [".LastResort", "LastResort", "lastresort"] {
            assert!(is_placeholder_family(name), "{name}");
        }
        assert!(!is_placeholder_family("Noto Sans"));
    }

    #[test]
    fn draw_db_repairs_generics_but_measure_db_keeps_defaults() {
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(repo_path("tests/fonts/NotoSans"))
            .build();
        let sans = Query {
            families: &[Family::SansSerif],
            ..Default::default()
        };
        assert!(set.measure_db().query(&sans).is_none(), "Arial is absent");
        let draw = set.draw_db();
        assert_eq!(draw.family_name(&Family::SansSerif), "Noto Sans");
        assert_eq!(draw.family_name(&Family::Serif), "Noto Sans");
    }

    #[test]
    fn generic_repair_never_falls_back_to_a_bundled_or_placeholder_face() {
        let mut db = Database::new();
        push_family(&mut db, ".LastResort");
        let bundled = db.load_font_source(Source::Binary(Arc::new(
            std::fs::read(repo_path(
                "assets/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf",
            ))
            .unwrap(),
        )));
        repair_generic_families(&mut db, |id| bundled.contains(&id));
        assert_eq!(db.family_name(&Family::SansSerif), "Arial", "unchanged");
        push_family(&mut db, "Plain Face");
        repair_generic_families(&mut db, |id| bundled.contains(&id));
        assert_eq!(db.family_name(&Family::SansSerif), "Plain Face");
    }

    #[cfg(feature = "bundled-fonts")]
    #[test]
    fn legacy_measurer_never_uses_a_bundled_face() {
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(true)
            .build();
        let id = set
            .measure_db()
            .query(&Query {
                families: &[Family::Name("Noto Sans Khmer")],
                ..Default::default()
            })
            .expect("bundled Khmer is in the measure db");
        assert!(set.is_bundled(id));
        assert!(set.draw_db().face(id).is_some(), "same ids in the draw db");
        assert_eq!(
            set.legacy_measure_ascii("abc", 16.0, "Noto Sans Khmer"),
            None,
            "the legacy measurer must fall back, not measure with Khmer"
        );
    }

    /// The ASCII path must see exactly the database the crate used before
    /// font sets: system fonts only, same order, fontdb's default generics.
    #[test]
    fn default_legacy_db_is_exactly_the_system_database() {
        let faces = |db: &Database| -> Vec<String> {
            db.faces()
                .map(|f| format!("{:?} {} {:?}", f.source, f.index, f.families))
                .chain([db.family_name(&Family::SansSerif).to_string()])
                .collect()
        };
        let mut system = Database::new();
        system.load_system_fonts();
        assert_eq!(faces(FontSet::default_set().legacy_db()), faces(&system));
    }

    #[test]
    fn legacy_measurer_measures_with_the_sets_own_faces() {
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(repo_path("tests/fonts/NotoSans"))
            .sans_serif_family("Noto Sans")
            .build();
        let width = set
            .legacy_measure_ascii("Hello", 16.0, "sans-serif")
            .expect("Noto Sans measures");
        assert!(width > 30.0 && width < 50.0, "{width}");
        assert_eq!(set.legacy_measure_ascii("Hello", 16.0, "Arial"), None);
    }
}
