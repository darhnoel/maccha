//! usvg font resolution: PNG output and the vector scene draw with the faces
//! layout measured.
//!
//! usvg's own fallback takes the first face in the database that has a char,
//! which on macOS is `.LastResort` (a box for every codepoint). The options
//! built here resolve fallbacks with the text resolver instead, so a glyph
//! usvg cannot find in the span's font comes from the face the layout
//! measured it with.

use std::sync::Arc;

use fontdb::{Database, Family, ID, Query, Stretch, Style, Weight};
use usvg::{Font, FontFamily, FontResolver, FontStretch, FontStyle};

use crate::text::fonts::FontSet;
use crate::text::measure::NORMAL_WEIGHT;
use crate::text::resolve::{find_face, is_placeholder_face};
use crate::text::script::{label_hint, script_of};

impl FontSet {
    /// usvg options that draw with this set: for rasterizing (or otherwise
    /// converting) SVG rendered with it. The type is
    /// [`mermaidrs::usvg::Options`](crate::usvg::Options), the `usvg` this
    /// crate re-exports.
    ///
    /// * `fontdb` is the set's draw database: system, bundled and added
    ///   fonts, with `sans-serif`/`serif` repaired.
    /// * Fonts are selected as usvg does by default, except that a
    ///   placeholder face such as macOS's `.LastResort` is skipped.
    /// * A char the span's font lacks falls back through the same steps
    ///   layout used to measure it, with `font_family` as the theme list,
    ///   never to a placeholder face. Fallback resolves only over the set's
    ///   own faces: fonts a caller adds to the returned options (for example
    ///   with `fontdb_mut`) are used only where a `font-family` names them.
    /// * `font_family` (usvg's default family) is the first entry of
    ///   `font_family`, or `Inter` when the list is empty.
    pub fn usvg_options(self: &Arc<Self>, font_family: &str) -> usvg::Options<'static> {
        let fonts = Arc::clone(self);
        let theme_family = font_family.to_string();
        // usvg's database is the draw database or a copy of it with fonts
        // added, so the draw database's face ids are valid in it.
        let select_fallback = move |c: char, used: &[ID], _: &mut Arc<Database>| {
            let grapheme = c.to_string();
            let script = script_of(&grapheme, label_hint(&grapheme));
            find_face(
                &fonts,
                &grapheme,
                &theme_family,
                script,
                NORMAL_WEIGHT,
                used,
            )
        };
        usvg::Options {
            font_family: primary_font(font_family),
            fontdb: self.draw_db(),
            font_resolver: FontResolver {
                select_font: Box::new(|font: &Font, db: &mut Arc<Database>| select_font(font, db)),
                select_fallback: Box::new(select_fallback),
            },
            ..Default::default()
        }
    }
}

/// The first family of a CSS `font-family` list, unquoted (single or double
/// quotes); `Inter` when the list is empty.
fn primary_font(fonts: &str) -> String {
    fonts
        .split(',')
        .map(|s| s.trim().trim_matches(['"', '\'']))
        .find(|s| !s.is_empty())
        .unwrap_or("Inter")
        .to_string()
}

/// usvg's default selector (`FontResolver::default_font_selector`): the
/// span's families, then `serif`, at the span's weight, stretch and style.
/// A placeholder result is skipped and the search goes on with the next
/// family. One family at a time is the same as fontdb's multi-family query,
/// which also stops at the first family with any face.
///
/// Unlike fontdb, which compares family names exactly, a named family
/// matches a face's family whatever its ASCII case, as CSS and measurement
/// do: the theme's `trebuchet ms` draws with Trebuchet MS, the face layout
/// measured, not with the `serif` fallback.
fn select_font(font: &Font, db: &Database) -> Option<ID> {
    let names: Vec<Option<String>> = font
        .families()
        .iter()
        .map(|family| match family {
            FontFamily::Named(name) => Some(canonical_family(db, name)),
            _ => None,
        })
        .collect();
    let families = font
        .families()
        .iter()
        .zip(&names)
        .map(|(family, name)| match (family, name) {
            (_, Some(name)) => Family::Name(name),
            (FontFamily::Named(name), None) => Family::Name(name),
            (FontFamily::Serif, None) => Family::Serif,
            (FontFamily::SansSerif, None) => Family::SansSerif,
            (FontFamily::Cursive, None) => Family::Cursive,
            (FontFamily::Fantasy, None) => Family::Fantasy,
            (FontFamily::Monospace, None) => Family::Monospace,
        })
        .chain([Family::Serif]);
    let stretch = match font.stretch() {
        FontStretch::UltraCondensed => Stretch::UltraCondensed,
        FontStretch::ExtraCondensed => Stretch::ExtraCondensed,
        FontStretch::Condensed => Stretch::Condensed,
        FontStretch::SemiCondensed => Stretch::SemiCondensed,
        FontStretch::Normal => Stretch::Normal,
        FontStretch::SemiExpanded => Stretch::SemiExpanded,
        FontStretch::Expanded => Stretch::Expanded,
        FontStretch::ExtraExpanded => Stretch::ExtraExpanded,
        FontStretch::UltraExpanded => Stretch::UltraExpanded,
    };
    let style = match font.style() {
        FontStyle::Normal => Style::Normal,
        FontStyle::Italic => Style::Italic,
        FontStyle::Oblique => Style::Oblique,
    };
    families
        .filter_map(|family| {
            db.query(&Query {
                families: &[family],
                weight: Weight(font.weight()),
                stretch,
                style,
            })
        })
        .find(|&id| !is_placeholder_face(db, id))
}

/// `name` as `db` spells it: the first face family equal to it ignoring
/// ASCII case, else `name` itself.
fn canonical_family(db: &Database, name: &str) -> String {
    db.faces()
        .flat_map(|face| &face.families)
        .map(|(family, _)| family)
        .find(|family| family.as_str() == name)
        .or_else(|| {
            db.faces()
                .flat_map(|face| &face.families)
                .map(|(family, _)| family)
                .find(|family| family.eq_ignore_ascii_case(name))
        })
        .map_or_else(|| name.to_string(), Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::fonts::is_placeholder_family;
    use crate::text::test_support::{repo_path, test_font_set};
    use crate::{RenderOptions, Theme};
    use fontdb::{FaceInfo, Language, Source};

    /// `(family, weight, glyph id)` of every glyph usvg laid out.
    fn glyphs(svg: &str, options: &usvg::Options<'_>) -> Vec<(String, u16, u32)> {
        fn walk(group: &usvg::Group, out: &mut Vec<(fontdb::ID, u32)>) {
            for node in group.children() {
                match node {
                    usvg::Node::Group(g) => walk(g, out),
                    usvg::Node::Text(text) => out.extend(
                        text.layouted()
                            .iter()
                            .flat_map(|span| &span.positioned_glyphs)
                            .map(|glyph| (glyph.font, glyph.id.0)),
                    ),
                    _ => {}
                }
            }
        }
        let tree = usvg::Tree::from_str(svg, options).unwrap();
        let mut found = Vec::new();
        walk(tree.root(), &mut found);
        found
            .into_iter()
            .map(|(id, glyph)| {
                let face = tree.fontdb().face(id).unwrap();
                (face.families[0].0.clone(), face.weight.0, glyph)
            })
            .collect()
    }

    fn text_svg(attrs: &str, text: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="50"><text x="0" y="30" {attrs}>{text}</text></svg>"#
        )
    }

    /// A face from `path` renamed `.LastResort`, the way macOS lists its
    /// placeholder font.
    fn placeholder(path: &str) -> FaceInfo {
        FaceInfo {
            id: ID::dummy(),
            source: Source::Binary(Arc::new(std::fs::read(repo_path(path)).unwrap())),
            index: 0,
            families: vec![(".LastResort".to_string(), Language::English_UnitedStates)],
            post_script_name: "LastResort".to_string(),
            style: Style::Normal,
            weight: Weight::NORMAL,
            stretch: Stretch::Normal,
            monospaced: false,
        }
    }

    /// Noto Sans and Noto Sans Khmer, after two placeholder faces that cover
    /// Latin and Khmer.
    fn set_with_placeholders() -> Arc<FontSet> {
        let khmer = "assets/fonts/NotoSansKhmer/NotoSansKhmer-Regular.ttf";
        Arc::new(
            FontSet::builder()
                .system_fonts(false)
                .bundled_fonts(false)
                .add_face_info(placeholder("tests/fonts/NotoSans/NotoSans-Regular.ttf"))
                .add_face_info(placeholder(khmer))
                .add_font_dir(repo_path("tests/fonts/NotoSans"))
                .add_font_file(repo_path(khmer))
                .sans_serif_family("Noto Sans")
                .build(),
        )
    }

    /// A Latin run then a Khmer run in one label: usvg 0.47–0.50 panics or
    /// drops glyphs when one text chunk mixes the two faces, so each run must
    /// be a chunk of its own. Every glyph is drawn, none is `.notdef`, and
    /// each chunk draws with one face.
    #[test]
    fn latin_then_khmer_line_draws_every_glyph() {
        let fonts = test_font_set();
        let theme = Theme::modern();
        let input = "flowchart LR\n  A[\"Order ការបញ្ជាទិញ\"] --> B[\"Food ម្ហូបអាហារ\"]\n";
        let svg = crate::render_with_options(
            input,
            RenderOptions::default().with_fonts(Arc::clone(&fonts)),
        )
        .unwrap();
        let options = fonts.usvg_options(&theme.font_family);
        let parse = std::panic::AssertUnwindSafe(|| usvg::Tree::from_str(&svg, &options));
        let tree = std::panic::catch_unwind(parse)
            .expect("usvg must not panic")
            .unwrap();
        fn texts<'a>(group: &'a usvg::Group, out: &mut Vec<&'a usvg::Text>) {
            for node in group.children() {
                match node {
                    usvg::Node::Group(g) => texts(g, out),
                    usvg::Node::Text(text) => out.push(text),
                    _ => {}
                }
            }
        }
        let mut found = Vec::new();
        texts(tree.root(), &mut found);
        let mut drawn = String::new();
        for text in found {
            let chunks: String = text.chunks().iter().map(|c| c.text()).collect();
            let glyphs: Vec<_> = text
                .layouted()
                .iter()
                .flat_map(|span| &span.positioned_glyphs)
                .collect();
            let glyph_text: String = glyphs.iter().map(|g| g.text.as_str()).collect();
            assert_eq!(glyph_text, chunks, "every char is drawn");
            assert!(glyphs.iter().all(|g| g.id.0 != 0), "no .notdef in {chunks}");
            for chunk in text.chunks() {
                let families: Vec<_> = chunk.spans().iter().map(|s| s.font().families()).collect();
                assert!(families.windows(2).all(|w| w[0] == w[1]), "{families:?}");
            }
            drawn.push_str(&chunks);
        }
        assert!(drawn.contains("Order ការបញ្ជាទិញ"), "{drawn}");
        assert!(drawn.contains("Food ម្ហូបអាហារ"), "{drawn}");
    }

    #[test]
    fn png_khmer_has_no_notdef_glyphs() {
        let fonts = test_font_set();
        let input =
            std::fs::read_to_string(repo_path("tests/i18n/fixtures/km/flowchart.mmd")).unwrap();
        let theme = Theme::modern();
        let svg = crate::render_with_options(
            &input,
            RenderOptions::default().with_fonts(Arc::clone(&fonts)),
        )
        .unwrap();
        let glyphs = glyphs(&svg, &fonts.usvg_options(&theme.font_family));
        assert!(
            glyphs
                .iter()
                .any(|(family, ..)| family == "Noto Sans Khmer")
        );
        for (family, _, glyph) in &glyphs {
            assert_ne!(*glyph, 0, "{family} drew .notdef");
            assert!(!is_placeholder_family(family));
        }
    }

    #[cfg(feature = "scene")]
    #[test]
    fn scene_khmer_renders_with_test_fonts() {
        let input =
            std::fs::read_to_string(repo_path("tests/i18n/fixtures/km/flowchart.mmd")).unwrap();
        let scene =
            crate::render_scene(&input, RenderOptions::default().with_fonts(test_font_set()))
                .unwrap();
        assert!(!scene.commands.is_empty());
    }

    #[test]
    fn fallback_skips_placeholder_faces() {
        let fonts = set_with_placeholders();
        let svg = text_svg(r#"font-family="sans-serif""#, "ប្រព័ន្ធ");
        // usvg's own fallback takes the first face with the char.
        let default = usvg::Options {
            fontdb: fonts.draw_db(),
            ..Default::default()
        };
        assert!(
            glyphs(&svg, &default)
                .iter()
                .any(|(family, ..)| family == ".LastResort")
        );
        let ours = glyphs(&svg, &fonts.usvg_options("sans-serif"));
        assert!(!ours.is_empty());
        for (family, _, glyph) in ours {
            assert_eq!(family, "Noto Sans Khmer");
            assert_ne!(glyph, 0);
        }
    }

    #[test]
    fn select_font_skips_placeholders_and_keeps_the_weight() {
        let fonts = set_with_placeholders();
        let bold = text_svg(
            r#"font-family="'.LastResort', sans-serif" font-weight="bold""#,
            "Hi",
        );
        // usvg's own selector takes the first family that has any face.
        let default = usvg::Options {
            fontdb: fonts.draw_db(),
            ..Default::default()
        };
        assert!(
            glyphs(&bold, &default)
                .iter()
                .all(|(family, ..)| family == ".LastResort")
        );
        let glyphs = glyphs(&bold, &fonts.usvg_options("sans-serif"));
        assert!(!glyphs.is_empty());
        for (family, weight, _) in glyphs {
            assert_eq!((family.as_str(), weight), ("Noto Sans", 700));
        }
    }

    /// usvg lets callers add fonts to the options' database; that clones it,
    /// and fallback must still resolve over the set's faces.
    #[test]
    fn fallback_works_after_the_caller_adds_fonts() {
        let fonts = test_font_set();
        let mut options = fonts.usvg_options("sans-serif");
        let bytes = std::fs::read(repo_path("tests/fonts/NotoSans/NotoSans-Regular.ttf")).unwrap();
        options.fontdb_mut().load_font_data(bytes);
        assert!(!Arc::ptr_eq(&options.fontdb, &fonts.draw_db()));
        let svg = text_svg(r#"font-family="sans-serif""#, "ប្រព័ន្ធ");
        let glyphs = glyphs(&svg, &options);
        assert!(!glyphs.is_empty());
        for (family, _, glyph) in glyphs {
            assert_eq!(family, "Noto Sans Khmer");
            assert_ne!(glyph, 0);
        }
    }

    #[test]
    fn options_use_the_first_family_and_the_draw_database() {
        let fonts = test_font_set();
        let options = fonts.usvg_options("\"trebuchet ms\", verdana, arial");
        assert_eq!(options.font_family, "trebuchet ms");
        assert!(Arc::ptr_eq(&options.fontdb, &fonts.draw_db()));
        assert_eq!(fonts.usvg_options(" , ").font_family, "Inter");
        // The default theme quotes its first family with single quotes.
        let options = fonts.usvg_options("'trebuchet ms', verdana, arial");
        assert_eq!(options.font_family, "trebuchet ms");
    }

    /// Family names match whatever their case, as in measurement: the
    /// theme's `trebuchet ms` draws with Trebuchet MS.
    #[test]
    fn select_font_matches_family_names_case_insensitively() {
        let fonts = test_font_set();
        for family in ["noto sans jp", "'NOTO SANS JP'", "Noto Sans JP"] {
            let svg = text_svg(&format!(r#"font-family="{family}, sans-serif""#), "Hello");
            let drawn = glyphs(&svg, &fonts.usvg_options("sans-serif"));
            assert!(!drawn.is_empty());
            for (face, _, _) in drawn {
                assert_eq!(face, "Noto Sans JP", "{family}");
            }
        }
    }
}
