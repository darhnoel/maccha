//! Which font draws each part of a line.
//!
//! [`resolve_runs`] walks a line's grapheme clusters and gives each one a
//! face from the set's draw database:
//!
//! 1. the first family of the `font-family` list whose face has a real glyph
//!    for every char of the grapheme;
//! 2. else the first installed family of the script's preference list
//!    ([`preference_list`]) that covers it;
//! 3. else the first covering face of the database, by family name;
//! 4. else none: the grapheme is unresolved.
//!
//! Placeholder families never resolve. Whitespace and U+200B join the run
//! next to them, and consecutive graphemes with the same face form one run.
//! Measuring, drawing and SVG emission all use these runs, so they agree.

use std::collections::HashMap;
use std::ops::Range;
use std::sync::{Mutex, OnceLock};

use fontdb::{Database, FaceInfo, Family, ID, Language, Query, Stretch, Style, Weight};
use ttf_parser::Face;

use crate::text::fonts::{FontSet, canonical_family_name, generic_family, is_placeholder_family};
use crate::text::measure::strip_zero_width_spaces;
use crate::text::script::{Script, label_hint, preference_list, script_of};
use crate::text::segment::grapheme_boundaries;

/// A stretch of a line drawn with one face.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ResolvedRun {
    /// Byte range in the line.
    pub range: Range<usize>,
    /// The face, or `None` when no face in the set covers the run.
    pub face: Option<ID>,
    /// The face's family name, when resolved.
    pub family: Option<String>,
}

/// A run of text and the font family the resolver chose for it.
///
/// Fields may be added without a semver break.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TextRun {
    /// The run's text, exactly as in the input.
    pub text: String,
    /// The family that draws it, or `None` when no font in the set has its
    /// glyphs.
    pub family: Option<String>,
}

/// Cached resolution results, owned by a [`FontSet`].
#[derive(Default)]
pub(crate) struct ResolveCache {
    /// `(font_family, grapheme, script, weight)` → face. The script is part
    /// of the key because a Han grapheme resolves by the label's hint.
    graphemes: Mutex<HashMap<(String, String, Script, u16), Option<ID>>>,
    /// Non-placeholder faces of the draw database, in step 3 order.
    by_family_name: OnceLock<Vec<ID>>,
}

/// Split `line`, set at CSS font `weight`, into runs that each draw with one
/// face. An empty line has no runs.
pub(crate) fn resolve_runs(
    fonts: &FontSet,
    line: &str,
    font_family: &str,
    weight: u16,
) -> Vec<ResolvedRun> {
    let db = fonts.draw_db();
    let hint = label_hint(line);
    let mut runs: Vec<ResolvedRun> = Vec::new();
    // Start of the neutral graphemes that open the line.
    let mut leading: Option<usize> = None;
    for pair in grapheme_boundaries(line).windows(2) {
        let (start, end) = (pair[0], pair[1]);
        let grapheme = &line[start..end];
        if is_neutral(grapheme) {
            match runs.last_mut() {
                Some(run) => run.range.end = end,
                None => {
                    leading.get_or_insert(start);
                }
            }
            continue;
        }
        let script = script_of(grapheme, hint);
        let face = resolve_grapheme(fonts, grapheme, font_family, script, weight);
        match runs.last_mut() {
            Some(run) if run.face == face => run.range.end = end,
            _ => runs.push(ResolvedRun {
                range: leading.take().unwrap_or(start)..end,
                face,
                family: None,
            }),
        }
    }
    if runs.is_empty() && !line.is_empty() {
        runs.push(ResolvedRun {
            range: 0..line.len(),
            face: primary_face(fonts, font_family, weight),
            family: None,
        });
    }
    for run in &mut runs {
        run.family = run.face.and_then(|id| db.face(id)).map(family_name);
    }
    runs
}

/// The face usvg's default font selection picks for `font_family` at CSS
/// font `weight` in the draw database: the families in order, then `serif`,
/// at normal stretch and style. A placeholder result is skipped and the
/// search goes on with the next family.
pub(crate) fn primary_face(fonts: &FontSet, font_family: &str, weight: u16) -> Option<ID> {
    let db = fonts.draw_db();
    let mut families = usvg_families(font_family);
    families.push(FamilyName::Generic(Family::Serif));
    families
        .iter()
        .filter_map(|family| query_weight(&db, family.as_family(), weight))
        .find(|&id| !is_placeholder_face(&db, id))
}

/// Resolve the fonts for `text` with the `font_family` list a theme uses, at
/// CSS font `weight` (400 is normal, 700 bold).
///
/// Each run's text is a slice of `text` with U+200B removed, in order, so the
/// runs concatenate to `text` without its U+200B characters. Runs left empty
/// are dropped. Whitespace belongs to the run before it.
pub fn resolve_fonts_for(
    fonts: &FontSet,
    text: &str,
    font_family: &str,
    weight: u16,
) -> Vec<TextRun> {
    resolve_runs(fonts, text, font_family, weight)
        .into_iter()
        .map(|run| TextRun {
            text: strip_zero_width_spaces(&text[run.range]).into_owned(),
            family: run.family,
        })
        .filter(|run| !run.text.is_empty())
        .collect()
}

/// [`find_face`] with no exclusions, cached per set.
fn resolve_grapheme(
    fonts: &FontSet,
    grapheme: &str,
    font_family: &str,
    script: Script,
    weight: u16,
) -> Option<ID> {
    let cache = &fonts.resolve_cache().graphemes;
    let key = (
        font_family.to_string(),
        grapheme.to_string(),
        script,
        weight,
    );
    let hit = cache.lock().ok().and_then(|map| map.get(&key).copied());
    if let Some(face) = hit {
        return face;
    }
    // Resolve without the lock: the steps read the set's lazy databases.
    let face = find_face(fonts, grapheme, font_family, script, weight, &[]);
    if let Ok(mut map) = cache.lock() {
        map.insert(key, face);
    }
    face
}

/// Resolution steps 1–3 for one grapheme at CSS font `weight` in the set's
/// draw database, never returning a placeholder or an `exclude`d face. Steps
/// 1 and 2 query at `weight` (fontdb's CSS matching); step 3 takes the first
/// covering family by name and, within it, the face nearest `weight`.
pub(crate) fn find_face(
    fonts: &FontSet,
    grapheme: &str,
    font_family: &str,
    script: Script,
    weight: u16,
    exclude: &[ID],
) -> Option<ID> {
    let draw = fonts.draw_db();
    let db: &Database = &draw;
    let usable =
        |id: ID| !exclude.contains(&id) && !is_placeholder_face(db, id) && covers(db, id, grapheme);
    // 1. The font-family list. Bundled faces never answer for a generic.
    for family in theme_families(db, font_family) {
        if let Some(id) = query_weight(db, family.as_family(), weight)
            && !(family.is_generic() && fonts.is_bundled(id))
            && usable(id)
        {
            return Some(id);
        }
    }
    // 2. The script's preference list.
    if let Some(id) = preference_list(script)
        .iter()
        .filter_map(|name| query_weight(db, Family::Name(name), weight))
        .find(|&id| usable(id))
    {
        return Some(id);
    }
    // 3. Any face, by family name, nearest `weight` within that family.
    let order = by_family_name(fonts);
    let first = order.iter().copied().find(|&id| usable(id))?;
    let name = db.face(first).map(family_name);
    order
        .iter()
        .copied()
        .filter(|&id| db.face(id).map(family_name) == name && usable(id))
        .min_by_key(|&id| {
            // Every id comes from `by_family_name`, which lists the same
            // database's faces, so `face` is always `Some`.
            db.face(id).map(|face| {
                (
                    face.style != Style::Normal,
                    face.weight.0.abs_diff(weight),
                    face.stretch != Stretch::Normal,
                )
            })
        })
}

/// Whitespace and U+200B take the font of the run next to them.
pub(crate) fn is_neutral(grapheme: &str) -> bool {
    grapheme
        .chars()
        .all(|ch| ch.is_whitespace() || ch == '\u{200B}')
}

/// Joiners and variation selectors need no glyph of their own.
fn is_default_ignorable(ch: char) -> bool {
    matches!(
        ch,
        '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{E0100}'..='\u{E01EF}'
    )
}

/// Whether the face has a real (non-`.notdef`) glyph for every char of
/// `grapheme` that needs one.
fn covers(db: &Database, id: ID, grapheme: &str) -> bool {
    db.with_face_data(id, |data, index| {
        let Ok(face) = Face::parse(data, index) else {
            return false;
        };
        grapheme
            .chars()
            .filter(|&ch| !is_default_ignorable(ch))
            .all(|ch| face.glyph_index(ch).is_some_and(|glyph| glyph.0 != 0))
    })
    .unwrap_or(false)
}

pub(crate) fn is_placeholder_face(db: &Database, id: ID) -> bool {
    db.face(id).is_none_or(|face| {
        face.families
            .iter()
            .any(|(name, _)| is_placeholder_family(name))
    })
}

/// The face's English (US) family name, else its first one.
fn family_name(face: &FaceInfo) -> String {
    face.families
        .iter()
        .find(|(_, language)| *language == Language::English_UnitedStates)
        .or(face.families.first())
        .map(|(name, _)| name.clone())
        .unwrap_or_default()
}

fn query_weight(db: &Database, family: Family<'_>, weight: u16) -> Option<ID> {
    db.query(&Query {
        families: &[family],
        weight: Weight(weight),
        stretch: Stretch::Normal,
        style: Style::Normal,
    })
}

/// Step 3's order over the draw database: family name, then upright,
/// normal-weight, normal-width faces first, then database order. Placeholders
/// are left out.
fn by_family_name(fonts: &FontSet) -> &[ID] {
    fonts.resolve_cache().by_family_name.get_or_init(|| {
        let draw = fonts.draw_db();
        let db: &Database = &draw;
        let mut faces: Vec<_> = db
            .faces()
            .filter(|face| !is_placeholder_face(db, face.id))
            .map(|face| {
                (
                    family_name(face),
                    face.style != Style::Normal,
                    face.weight.0.abs_diff(Weight::NORMAL.0),
                    face.stretch != Stretch::Normal,
                    face.id,
                )
            })
            .collect();
        faces.sort();
        faces.into_iter().map(|(.., id)| id).collect()
    })
}

/// One entry of a `font-family` list.
enum FamilyName {
    Generic(Family<'static>),
    Name(String),
}

impl FamilyName {
    fn as_family(&self) -> Family<'_> {
        match self {
            FamilyName::Generic(family) => *family,
            FamilyName::Name(name) => Family::Name(name),
        }
    }

    fn is_generic(&self) -> bool {
        matches!(self, FamilyName::Generic(_))
    }
}

/// The list as the legacy measurer reads it: quotes stripped, CSS and UI
/// generics mapped, names matched case-insensitively; empty means
/// `sans-serif`.
fn theme_families(db: &Database, font_family: &str) -> Vec<FamilyName> {
    let mut families: Vec<FamilyName> = font_family
        .split(',')
        .map(|part| part.trim().trim_matches('"').trim_matches('\''))
        .filter(|raw| !raw.is_empty())
        .map(|raw| match generic_family(raw) {
            Some(family) => FamilyName::Generic(family),
            None => {
                FamilyName::Name(canonical_family_name(db, raw).unwrap_or_else(|| raw.to_string()))
            }
        })
        .collect();
    if families.is_empty() {
        families.push(FamilyName::Generic(Family::SansSerif));
    }
    families
}

/// The list as usvg (svgtypes) reads it: quoted names verbatim, unquoted
/// words joined by one space, only the five CSS generic keywords, and names
/// matched exactly.
fn usvg_families(font_family: &str) -> Vec<FamilyName> {
    font_family
        .split(',')
        .map(str::trim)
        .filter_map(|part| {
            if let Some(quote) = part.chars().next().filter(|&ch| ch == '"' || ch == '\'') {
                let inner = &part[1..];
                let name = inner.strip_suffix(quote).unwrap_or(inner);
                return Some(FamilyName::Name(name.to_string()));
            }
            let joined = part.split_whitespace().collect::<Vec<_>>().join(" ");
            Some(match joined.as_str() {
                "" => return None,
                "serif" => FamilyName::Generic(Family::Serif),
                "sans-serif" => FamilyName::Generic(Family::SansSerif),
                "cursive" => FamilyName::Generic(Family::Cursive),
                "fantasy" => FamilyName::Generic(Family::Fantasy),
                "monospace" => FamilyName::Generic(Family::Monospace),
                _ => FamilyName::Name(joined),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::test_support::{repo_path, test_font_set};
    use fontdb::{FaceInfo, Language, Source, Stretch, Style, Weight};
    use std::sync::Arc;

    fn runs(line: &str, font_family: &str) -> Vec<(String, Option<String>)> {
        let set = test_font_set();
        resolve_runs(&set, line, font_family, 400)
            .into_iter()
            .map(|run| (line[run.range].to_string(), run.family))
            .collect()
    }

    fn one(text: &str, family: &str) -> Vec<(String, Option<String>)> {
        vec![(text.to_string(), Some(family.to_string()))]
    }

    #[test]
    fn khmer_line_resolves_to_noto_sans_khmer() {
        let line = "ប្រព័ន្ធ";
        assert_eq!(runs(line, "sans-serif"), one(line, "Noto Sans Khmer"));
        let set = test_font_set();
        let run = &resolve_runs(&set, line, "sans-serif", 400)[0];
        assert_eq!(run.range, 0..line.len());
        assert!(run.face.is_some());
    }

    #[test]
    fn mixed_khmer_latin_splits_into_two_runs_with_space_kept_left() {
        assert_eq!(
            runs("ចូល login", "sans-serif"),
            [
                ("ចូល ".to_string(), Some("Noto Sans Khmer".to_string())),
                ("login".to_string(), Some("Noto Sans".to_string())),
            ]
        );
    }

    #[test]
    fn japanese_han_follows_kana_hint() {
        assert_eq!(
            runs("漢字とかな", "sans-serif"),
            one("漢字とかな", "Noto Sans JP")
        );
    }

    /// The brief's `你好世界` is not in the CJK test subsets (they keep only
    /// fixture characters), so this uses words from `zh/flowchart.mmd`.
    #[test]
    fn chinese_without_kana_uses_sc() {
        assert_eq!(
            runs("用户名和密码", "sans-serif"),
            one("用户名和密码", "Noto Sans SC")
        );
        assert_eq!(
            runs("密码是否正确？", "sans-serif"),
            one("密码是否正确？", "Noto Sans SC"),
            "fullwidth punctuation follows the Chinese hint"
        );
    }

    #[test]
    fn han_resolution_is_cached_per_hint() {
        assert_eq!(
            runs("漢字とかな", "sans-serif"),
            one("漢字とかな", "Noto Sans JP")
        );
        assert_eq!(runs("漢字", "sans-serif"), one("漢字", "Noto Sans SC"));
    }

    #[test]
    fn korean_resolves_to_kr() {
        assert_eq!(
            runs("사용자 로그인", "sans-serif"),
            one("사용자 로그인", "Noto Sans KR")
        );
    }

    #[test]
    fn thai_resolves_to_noto_sans_thai() {
        let line = "ผู้ใช้เข้าสู่ระบบ";
        assert_eq!(runs(line, "sans-serif"), one(line, "Noto Sans Thai"));
    }

    #[test]
    fn theme_family_that_covers_resolves_first_case_insensitively() {
        // The JP subset has printable ASCII, so step 1 picks it over Noto Sans.
        assert_eq!(
            runs("ចូល login", "'noto sans jp', sans-serif"),
            [
                ("ចូល ".to_string(), Some("Noto Sans Khmer".to_string())),
                ("login".to_string(), Some("Noto Sans JP".to_string())),
            ]
        );
    }

    #[test]
    fn uncovered_common_grapheme_resolves_by_family_name() {
        // Noto Sans has no fullwidth `？`; with no CJK hint there is no
        // preference list, and "Noto Sans JP" sorts first of the faces that
        // have it.
        assert_eq!(
            runs("ok？", "sans-serif"),
            [
                ("ok".to_string(), Some("Noto Sans".to_string())),
                ("？".to_string(), Some("Noto Sans JP".to_string())),
            ]
        );
    }

    #[test]
    fn unresolved_when_no_face_covers() {
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(repo_path("tests/fonts/NotoSans"))
            .build();
        let line = "ចូល login";
        let runs = resolve_runs(&set, line, "sans-serif", 400);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert_eq!(&line[runs[0].range.clone()], "ចូល ");
        assert_eq!((runs[0].face, runs[0].family.as_deref()), (None, None));
        assert_eq!(runs[1].family.as_deref(), Some("Noto Sans"));
    }

    #[test]
    fn neutral_only_line_is_single_primary_run() {
        let set = test_font_set();
        let line = " \u{200B}\t ";
        let runs = resolve_runs(&set, line, "sans-serif", 400);
        let primary = primary_face(&set, "sans-serif", 400);
        assert!(primary.is_some());
        assert_eq!(
            runs,
            [ResolvedRun {
                range: 0..line.len(),
                face: primary,
                family: Some("Noto Sans".to_string()),
            }]
        );
        assert!(resolve_runs(&set, "", "sans-serif", 400).is_empty());
    }

    #[test]
    fn leading_neutral_joins_the_following_run() {
        assert_eq!(
            runs(" \u{200B}ចូល login ", "sans-serif"),
            [
                (
                    " \u{200B}ចូល ".to_string(),
                    Some("Noto Sans Khmer".to_string())
                ),
                ("login ".to_string(), Some("Noto Sans".to_string())),
            ]
        );
    }

    #[test]
    fn primary_face_follows_usvg_family_matching() {
        let set = test_font_set();
        let family = |id: Option<ID>| {
            id.and_then(|id| set.draw_db().face(id).map(|f| f.families[0].0.clone()))
        };
        assert_eq!(
            family(primary_face(&set, "sans-serif", 400)).as_deref(),
            Some("Noto Sans")
        );
        assert_eq!(
            family(primary_face(
                &set,
                "Missing, 'Noto Sans Thai', sans-serif",
                400
            ))
            .as_deref(),
            Some("Noto Sans Thai")
        );
        // usvg matches names exactly: a lowercase name falls through.
        assert_eq!(
            family(primary_face(&set, "noto sans thai, sans-serif", 400)).as_deref(),
            Some("Noto Sans")
        );
        // `serif` is appended, and the draw database maps it to Noto Sans.
        assert_eq!(
            family(primary_face(&set, "Missing", 400)).as_deref(),
            Some("Noto Sans")
        );
    }

    fn renamed_face(path: &str, family: &str) -> FaceInfo {
        FaceInfo {
            id: ID::dummy(),
            source: Source::Binary(Arc::new(std::fs::read(repo_path(path)).unwrap())),
            index: 0,
            families: vec![(family.to_string(), Language::English_UnitedStates)],
            post_script_name: family.replace([' ', '.'], ""),
            style: Style::Normal,
            weight: Weight::NORMAL,
            stretch: Stretch::Normal,
            monospaced: false,
        }
    }

    #[test]
    fn placeholder_family_never_chosen() {
        // A Thai face renamed `.LastResort`: it covers Thai, sorts first by
        // family name, and is named in the theme list, yet never resolves.
        let set = FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(repo_path("tests/fonts/NotoSans"))
            .add_face_info(renamed_face(
                "tests/fonts/NotoSansThai/NotoSansThai-Regular.ttf",
                ".LastResort",
            ))
            .sans_serif_family("Noto Sans")
            .build();
        for font_family in ["sans-serif", ".LastResort, sans-serif", "LastResort"] {
            let runs = resolve_runs(&set, "ผู้ใช้", font_family, 400);
            assert_eq!(runs.len(), 1, "{font_family}: {runs:?}");
            assert_eq!(runs[0].face, None, "{font_family}");
        }
        let primary = primary_face(&set, ".LastResort, sans-serif", 400);
        let name = primary.and_then(|id| set.draw_db().face(id).map(|f| f.families[0].0.clone()));
        assert_eq!(name.as_deref(), Some("Noto Sans"));
    }

    #[test]
    fn public_runs_concatenate_to_the_input() {
        let set = test_font_set();
        let text = "ចូល login 漢字とかな";
        let runs = resolve_fonts_for(&set, text, "sans-serif", 400);
        assert_eq!(
            runs.iter().map(|r| r.text.as_str()).collect::<String>(),
            text
        );
        assert_eq!(
            runs.iter().map(|r| r.family.as_deref()).collect::<Vec<_>>(),
            [
                Some("Noto Sans Khmer"),
                Some("Noto Sans"),
                Some("Noto Sans JP")
            ]
        );
    }

    #[test]
    fn public_runs_drop_zero_width_spaces() {
        let set = test_font_set();
        let runs = resolve_fonts_for(&set, "\u{200B}ចូល\u{200B} login\u{200B}", "sans-serif", 400);
        assert_eq!(
            runs,
            [
                TextRun {
                    text: "ចូល ".to_string(),
                    family: Some("Noto Sans Khmer".to_string()),
                },
                TextRun {
                    text: "login".to_string(),
                    family: Some("Noto Sans".to_string()),
                },
            ]
        );
        assert!(resolve_fonts_for(&set, "\u{200B}", "sans-serif", 400).is_empty());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn system_khmer_never_resolves_to_last_resort() {
        // The default set, and system fonts alone (no bundled Khmer), where
        // macOS offers Khmer Sangam MN / Khmer MN next to `.LastResort`.
        let system_only = Arc::new(FontSet::builder().bundled_fonts(false).build());
        let theme = crate::theme::Theme::mermaid_default().font_family;
        for set in [FontSet::default_set(), system_only] {
            for font_family in [theme.as_str(), "sans-serif", "Arial", "Khmer MN, Arial"] {
                let runs = resolve_runs(&set, "ប្រព័ន្ធ", font_family, 400);
                assert!(!runs.is_empty());
                for run in runs {
                    let family = run.family.expect("system Khmer resolves");
                    assert!(!is_placeholder_family(&family), "{font_family}: {family}");
                }
            }
        }
    }
}
