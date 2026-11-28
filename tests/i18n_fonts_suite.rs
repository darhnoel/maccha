//! The committed OFL test fonts under `tests/fonts`: they parse, ship their
//! licenses, and together cover every character in the i18n fixtures. M2's
//! font tests load exactly this directory with system fonts turned off.

use std::fs;
use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn files_with_ext(dir: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_with_ext(&path, exts, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| exts.contains(&e))
        {
            out.push(path);
        }
    }
}

fn font_files() -> Vec<PathBuf> {
    let mut out = Vec::new();
    files_with_ext(&root().join("tests/fonts"), &["ttf", "otf"], &mut out);
    out.sort();
    out
}

#[test]
fn every_test_font_parses() {
    let fonts = font_files();
    assert!(!fonts.is_empty(), "no fonts under tests/fonts");
    for path in fonts {
        let data = fs::read(&path).unwrap();
        assert!(
            ttf_parser::Face::parse(&data, 0).is_ok(),
            "{} does not parse",
            path.display()
        );
    }
}

#[test]
fn every_test_font_directory_ships_its_license() {
    let fonts_dir = root().join("tests/fonts");
    assert!(fonts_dir.is_dir(), "tests/fonts is missing");
    for entry in fs::read_dir(&fonts_dir).unwrap().flatten() {
        let dir = entry.path();
        if !dir.is_dir() {
            continue;
        }
        let license = ["OFL.txt", "LICENSE"]
            .iter()
            .map(|name| dir.join(name))
            .find(|p| p.is_file())
            .unwrap_or_else(|| panic!("{} has no OFL.txt or LICENSE", dir.display()));
        let text = fs::read_to_string(&license).unwrap();
        assert!(
            text.contains("SIL OPEN FONT LICENSE"),
            "{} is not the SIL OFL",
            license.display()
        );
        // The OFL body always *defines* "Reserved Font Name"; a font reserves a
        // name only in the copyright header above the license text.
        let header = text.split("-----").next().unwrap_or_default();
        assert!(
            !header.contains("Reserved Font Name"),
            "{} declares a Reserved Font Name; a subset could not keep the name",
            license.display()
        );
    }
}

#[test]
fn every_i18n_fixture_character_is_covered_by_a_test_font() {
    let font_data: Vec<Vec<u8>> = font_files().iter().map(|p| fs::read(p).unwrap()).collect();
    let faces: Vec<ttf_parser::Face> = font_data
        .iter()
        .filter_map(|d| ttf_parser::Face::parse(d, 0).ok())
        .collect();
    let mut fixtures = Vec::new();
    files_with_ext(&root().join("tests/i18n/fixtures"), &["mmd"], &mut fixtures);
    fixtures.sort();
    assert!(!fixtures.is_empty(), "no i18n fixtures found");

    let mut uncovered = Vec::new();
    for fixture in &fixtures {
        let text = fs::read_to_string(fixture).unwrap();
        let mut seen = std::collections::BTreeSet::new();
        for ch in text.chars() {
            if ch.is_whitespace() || matches!(ch, '\u{200B}'..='\u{200D}' | '\u{FEFF}') {
                continue;
            }
            if seen.insert(ch) && !faces.iter().any(|f| f.glyph_index(ch).is_some()) {
                let rel = fixture.strip_prefix(root()).unwrap().display().to_string();
                uncovered.push(format!("{rel}: '{ch}' U+{:04X}", ch as u32));
            }
        }
    }
    assert!(
        uncovered.is_empty(),
        "{} uncovered character(s):\n{}",
        uncovered.len(),
        uncovered.join("\n")
    );
}
