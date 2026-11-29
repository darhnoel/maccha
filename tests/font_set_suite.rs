//! `FontSet` construction from the committed fonts, with system fonts off so
//! the result does not depend on the machine.

use mermaidrs::text::FontSet;
use std::path::PathBuf;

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
