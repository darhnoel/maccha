//! `FontSet` construction from the committed fonts, with system fonts off so
//! the result does not depend on the machine.

use mermaidrs::__internal::render_with_timing;
use mermaidrs::__internal::text::{FontSet, TextRun, resolve_fonts_for, with_font_set};
use mermaidrs::{
    ParseError, RenderOptions, RenderOutput, RenderWarning, measure, render_strict,
    render_with_options, render_with_warnings,
};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Arc;

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn test_set() -> FontSet {
    FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(false)
        .add_font_dir(repo_path("tests/fonts"))
        .add_font_dir(repo_path("assets/fonts"))
        .sans_serif_family("Noto Sans")
        .build()
}

#[test]
fn test_set_has_exactly_the_committed_families() {
    assert_eq!(
        test_set().families(),
        [
            "Noto Sans",
            "Noto Sans JP",
            "Noto Sans KR",
            "Noto Sans Khmer",
            "Noto Sans SC",
            "Noto Sans Thai",
        ]
    );
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn bundled_set_contains_only_noto_sans_khmer() {
    let set = FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(true)
        .build();
    assert_eq!(set.families(), ["Noto Sans Khmer"]);
}

#[test]
fn add_font_data_registers_bytes() {
    let bytes = std::fs::read(repo_path("tests/fonts/NotoSans/NotoSans-Regular.ttf")).unwrap();
    let set = FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(false)
        .add_font_data(bytes)
        .build();
    assert_eq!(set.families(), ["Noto Sans"]);
}

#[test]
fn add_font_file_registers_one_file() {
    let set = FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(false)
        .add_font_file(repo_path(
            "tests/fonts/NotoSansThai/NotoSansThai-Regular.ttf",
        ))
        .build();
    assert_eq!(set.families(), ["Noto Sans Thai"]);
}

#[test]
fn debug_prints_the_face_count() {
    // NotoSans Regular + Bold, three CJK subsets, Thai, Khmer Regular + Bold.
    assert_eq!(format!("{:?}", test_set()), "FontSet { faces: 8, .. }");
}

#[test]
fn resolve_fonts_for_resolves_each_run_by_script() {
    let set = test_set();
    let runs = resolve_fonts_for(&set, "ចូល login", "sans-serif", 400);
    let pairs: Vec<_> = runs
        .iter()
        .map(|run| (run.text.as_str(), run.family.as_deref()))
        .collect();
    assert_eq!(
        pairs,
        [
            ("ចូល ", Some("Noto Sans Khmer")),
            ("login", Some("Noto Sans")),
        ]
    );
    for (text, family) in [
        ("漢字とかな", "Noto Sans JP"),
        ("用户名和密码", "Noto Sans SC"),
        ("사용자", "Noto Sans KR"),
        ("ผู้ใช้", "Noto Sans Thai"),
    ] {
        let runs = resolve_fonts_for(&set, text, "sans-serif", 400);
        assert_eq!(
            runs.iter()
                .map(|run| (run.text.as_str(), run.family.as_deref()))
                .collect::<Vec<_>>(),
            [(text, Some(family))],
        );
    }
}

#[test]
fn resolve_fonts_for_reports_unresolved_runs() {
    let set = FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(false)
        .add_font_dir(repo_path("tests/fonts/NotoSans"))
        .build();
    let runs = resolve_fonts_for(&set, "ចូល", "sans-serif", 400);
    let runs: Vec<(&str, Option<&str>)> = runs
        .iter()
        .map(|run: &TextRun| (run.text.as_str(), run.family.as_deref()))
        .collect();
    assert_eq!(runs, [("ចូល", None)]);
}

#[test]
fn every_km_fixture_svg_names_noto_sans_khmer() {
    let options = RenderOptions::default().with_fonts(Arc::new(test_set()));
    let dir = repo_path("tests/i18n/fixtures/km");
    let mut fixtures: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "mmd"))
        .collect();
    fixtures.sort();
    assert_eq!(fixtures.len(), 23, "one km fixture per diagram type");
    let mut failures = Vec::new();
    for path in fixtures {
        let input = std::fs::read_to_string(&path).unwrap();
        let svg = mermaidrs::render_with_options(&input, options.clone())
            .unwrap_or_else(|err| panic!("{}: {err}", path.display()));
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if !svg.contains("font-family=\"Noto Sans Khmer,") {
            failures.push(format!("{name}: no Noto Sans Khmer run"));
        }
        if svg.contains('\u{200B}') {
            failures.push(format!("{name}: emits U+200B"));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Only Noto Sans: no face covers Khmer or CJK.
fn noto_sans_only() -> Arc<FontSet> {
    Arc::new(
        FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(repo_path("tests/fonts/NotoSans"))
            .sans_serif_family("Noto Sans")
            .build(),
    )
}

fn fixture(rel: &str) -> String {
    std::fs::read_to_string(repo_path("tests/i18n/fixtures").join(rel)).unwrap()
}

/// The non-ASCII lines of `svg`, unescaped and trimmed. A non-ASCII line is
/// drawn as consecutive run tspans (`<tspan x=".." text-anchor="start"..>`),
/// one per run; a line's text is theirs joined.
fn drawn_non_ascii_lines(svg: &str) -> BTreeSet<String> {
    let line = regex::Regex::new(r#"(?:<tspan x="[^"]*" text-anchor="start"[^>]*>[^<]*</tspan>)+"#)
        .unwrap();
    let run = regex::Regex::new(r#"<tspan [^>]*>([^<]*)</tspan>"#).unwrap();
    line.find_iter(svg)
        .map(|m| {
            run.captures_iter(m.as_str())
                .map(|c| c[1].to_string())
                .collect::<String>()
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&quot;", "\"")
                .replace("&apos;", "'")
                .replace("&amp;", "&")
                .trim()
                .to_string()
        })
        .filter(|text| !text.is_empty() && !text.is_ascii())
        .collect()
}

/// Every warning is a Khmer `MissingGlyphs`, one per distinct drawn line.
fn assert_one_khmer_warning_per_drawn_line(output: &RenderOutput) {
    let mut texts = BTreeSet::new();
    for warning in &output.warnings {
        let RenderWarning::MissingGlyphs { text, script, .. } = warning else {
            panic!("unexpected warning {warning:?}");
        };
        assert_eq!(script, "Khmer", "{text}");
        texts.insert(text.clone());
    }
    assert_eq!(texts.len(), output.warnings.len(), "{:#?}", output.warnings);
    assert_eq!(texts, drawn_non_ascii_lines(&output.svg));
}

#[test]
fn withheld_fonts_warn_once_per_line_and_render() {
    let options = RenderOptions::default().with_fonts(noto_sans_only());
    let output = render_with_warnings(&fixture("km/flowchart.mmd"), options).unwrap();
    assert!(output.svg.contains("<svg"));
    assert!(!output.warnings.is_empty());
    assert_one_khmer_warning_per_drawn_line(&output);
}

#[test]
fn c4_wrap_probes_warn_only_for_drawn_lines() {
    let input = "C4Context\n    Person(customer, \"អតិថិជន\", \"អ្នកដែលមានគណនី នៅធនាគារ ហើយប្រើប្រាស់ ប្រព័ន្ធធនាគារ តាមអ៊ីនធឺណិត ជារៀងរាល់ថ្ងៃ សម្រាប់ការផ្ទេរប្រាក់ និងពិនិត្យសមតុល្យ\")\n";
    let options = RenderOptions::default().with_fonts(noto_sans_only());
    let output = render_with_warnings(input, options).unwrap();
    assert!(
        drawn_non_ascii_lines(&output.svg).len() > 2,
        "the description must wrap"
    );
    assert_one_khmer_warning_per_drawn_line(&output);
    let options = RenderOptions::default().with_fonts(noto_sans_only());
    let output = render_with_warnings(&fixture("km/c4.mmd"), options).unwrap();
    assert_one_khmer_warning_per_drawn_line(&output);
}

#[test]
fn an_outer_font_scope_applies_when_options_name_no_fonts() {
    let input = fixture("km/flowchart.mmd");
    let (output, outer) = with_font_set(noto_sans_only(), || {
        render_with_warnings(&input, RenderOptions::default()).unwrap()
    });
    assert_eq!(
        outer, output.warnings,
        "the render's warnings reach the outer scope too"
    );
    assert!(
        !output.warnings.is_empty(),
        "the outer Noto Sans set is used"
    );
    assert_one_khmer_warning_per_drawn_line(&output);
}

fn is_missing_glyphs(err: &mermaidrs::Error) -> bool {
    matches!(err, mermaidrs::Error::MissingGlyphs(err) if !err.warnings.is_empty())
}

#[test]
fn strict_fonts_errors_with_missing_glyphs_error() {
    let input = fixture("km/flowchart.mmd");
    let lenient = RenderOptions::default().with_fonts(noto_sans_only());
    let strict = lenient.clone().with_strict_fonts(true);

    let err = render_with_warnings(&input, strict.clone()).unwrap_err();
    assert!(is_missing_glyphs(&err), "{err}");
    let err = render_with_options(&input, strict.clone()).unwrap_err();
    assert!(is_missing_glyphs(&err), "{err}");
    let err = measure(&input, strict.clone()).unwrap_err();
    assert!(is_missing_glyphs(&err), "{err}");
    let err = render_with_timing(&input, strict.clone()).unwrap_err();
    assert!(is_missing_glyphs(&err), "{err}");
    let err = render_strict(&input, strict.clone()).unwrap_err();
    assert!(matches!(err, ParseError::MissingGlyphs(_)), "{err}");

    let svg = render_with_options(&input, lenient.clone()).unwrap();
    assert!(render_with_warnings(&input, lenient.clone()).is_ok());
    assert!(measure(&input, lenient.clone()).is_ok());
    assert_eq!(
        render_with_timing(&input, lenient.clone()).unwrap().svg,
        svg
    );
    assert_eq!(render_strict(&input, lenient).unwrap(), svg);
}

#[cfg(feature = "scene")]
#[test]
fn strict_fonts_errors_in_render_scene() {
    let input = fixture("km/flowchart.mmd");
    let lenient = RenderOptions::default().with_fonts(noto_sans_only());
    let err = mermaidrs::render_scene(&input, lenient.clone().with_strict_fonts(true)).unwrap_err();
    assert!(is_missing_glyphs(&err), "{err}");
    assert!(mermaidrs::render_scene(&input, lenient).is_ok());
}

#[cfg(feature = "bundled-fonts")]
fn bundled_only() -> FontSet {
    FontSet::builder()
        .system_fonts(false)
        .bundled_fonts(true)
        .build()
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn bundled_fonts_resolve_khmer_without_system_fonts() {
    let options = RenderOptions::default()
        .with_fonts(Arc::new(bundled_only()))
        .with_strict_fonts(true);
    let output = render_with_warnings(&fixture("km/flowchart.mmd"), options).unwrap();
    assert_eq!(output.warnings, []);
    assert!(output.svg.contains("Noto Sans Khmer"));
}

#[cfg(feature = "bundled-fonts")]
#[test]
fn bundled_fonts_never_answer_for_a_generic_family() {
    let set = bundled_only();
    for text in ["login", "ចូល login"] {
        let runs = resolve_fonts_for(&set, text, "sans-serif", 400);
        let latin = runs.iter().find(|run| run.text.contains("login")).unwrap();
        assert_ne!(latin.family.as_deref(), Some("Noto Sans Khmer"), "{text}");
    }
    let runs = resolve_fonts_for(&set, "ចូល", "sans-serif", 400);
    assert_eq!(runs[0].family.as_deref(), Some("Noto Sans Khmer"));
}
