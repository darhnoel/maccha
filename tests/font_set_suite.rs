//! `FontSet` construction from the committed fonts, with system fonts off so
//! the result does not depend on the machine.

use mermaidrs::RenderOptions;
use mermaidrs::text::{FontSet, TextRun, resolve_fonts_for};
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
    let runs = resolve_fonts_for(&set, "ចូល login", "sans-serif");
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
        assert_eq!(
            resolve_fonts_for(&set, text, "sans-serif"),
            [TextRun {
                text: text.to_string(),
                family: Some(family.to_string()),
            }],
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
    let runs = resolve_fonts_for(&set, "ចូល", "sans-serif");
    assert_eq!(
        runs,
        [TextRun {
            text: "ចូល".to_string(),
            family: None,
        }]
    );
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
