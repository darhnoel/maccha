//! Golden SVG harness for `maccha::__internal::render::render_svg_with_dimensions`.
//!
//! Record the base renders, then check a refactor against them:
//!
//! ```text
//! MACCHA_RENDER_GOLDEN=record cargo test --locked --profile release-fast --test render_golden -- --ignored
//! MACCHA_RENDER_GOLDEN=check  cargo test --locked --profile release-fast --test render_golden -- --ignored
//! ```
//!
//! Record at the base (M3a: the tag `css-base`, before any element wrapper
//! existed); record writes the output as is. Check strips the element
//! wrappers (`<g ... data-mmdr-kind=...>`, `tests/common/element_groups.rs`)
//! from the current output, and the CSS hooks (class attributes and
//! `!important` style attributes) from both sides, before comparing, so those
//! are the only changes it allows. `MACCHA_RENDER_GOLDEN_DIR` overrides the golden directory.
//!
//! The record and check tests need a profile without debug assertions (the
//! profile `mmdr` and `compare_renders.py` use): with them, the flowchart
//! layout's geometry assertions panic on some inputs before anything is
//! drawn. A panic that still happens is recorded as the input's output.
//!
//! Every corpus fixture (the `compare_renders.py` corpus: every diagram kind
//! is drawn through `render_svg_with_dimensions`, which dispatches to the
//! per-kind renderers) is rendered once per (theme preset, option variant),
//! the way `mmdr` does it: `load_config_with_theme`, the CLI overrides, the
//! `%%{init}%%` merge, `compute_layout`, then `render_svg_with_dimensions`.
//! Each SVG goes to `target/m3a/render-golden/<fixture>__<theme>__<variant>.svg`.
//! The recorded files are not committed.

#[allow(dead_code)]
#[path = "config_golden/corpus.rs"]
mod corpus;
#[path = "common/element_groups.rs"]
mod element_groups;

use maccha::__internal::config::{Config, load_config_with_theme};
use maccha::__internal::text::{FontSet, with_font_set};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const ENV: &str = "MACCHA_RENDER_GOLDEN";
/// Overrides the golden directory (default `target/m3a/render-golden`).
const DIR_ENV: &str = "MACCHA_RENDER_GOLDEN_DIR";

/// The `compare_renders.py` corpus directories.
const CORPUS_DIRS: [&str; 4] = [
    "tests/fixtures",
    "docs/comparison_sources",
    "benches/fixtures",
    "tests/i18n/fixtures",
];
/// Fixtures under this directory render with the committed test fonts.
const I18N_DIR: &str = "tests/i18n/fixtures";
/// The number of distinct theme presets (`base` and `mermaid` alias `default`).
const DISTINCT_THEMES: usize = 5;
/// The `mmdr -w/-H` path: explicit output dimensions.
const EXPLICIT_DIMENSIONS: (f32, f32) = (1200.0, 800.0);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn golden_dir() -> PathBuf {
    match std::env::var_os(DIR_ENV) {
        Some(dir) => PathBuf::from(dir),
        None => root().join("target/m3a/render-golden"),
    }
}

/// The `MACCHA_RENDER_GOLDEN` mode. These tests only run with
/// `--ignored`, so an unset or unknown value is a mistake, not a skip, and
/// so is a profile with debug assertions.
fn mode() -> String {
    let mode = match std::env::var(ENV) {
        Ok(mode) if mode == "record" || mode == "check" => mode,
        Ok(other) => panic!("{ENV}={other:?} is not a mode; use record or check"),
        Err(_) => panic!("set {ENV}=record or {ENV}=check"),
    };
    if cfg!(debug_assertions) {
        panic!("run the render golden with --profile release-fast (debug assertions are on)");
    }
    mode
}

/// The committed fonts, system fonts off, as `tests/i18n_suite.rs` uses.
fn test_font_set() -> Arc<FontSet> {
    Arc::new(
        FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(root().join("tests/fonts"))
            .add_font_dir(root().join("assets/fonts"))
            .sans_serif_family("Noto Sans")
            .build(),
    )
}

/// Sorted repo-relative paths of every `*.mmd` under [`CORPUS_DIRS`].
fn fixtures() -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
        let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()))
            .map(|entry| entry.expect("dir entry").path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "mmd") {
                out.push(path);
            }
        }
    }
    let root = root();
    let mut found = BTreeSet::new();
    for dir in CORPUS_DIRS {
        let mut paths = Vec::new();
        walk(&root.join(dir), &mut paths);
        for path in paths {
            let rel = path.strip_prefix(&root).expect("under root");
            found.insert(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    found.into_iter().collect()
}

/// The distinct theme presets, as `(name, base Config)`: every theme name
/// D2's corpus lists, deduplicated by the loaded config.
fn themes() -> Vec<(String, Config)> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for (_, name) in corpus::THEME_NAMES {
        let config = load_config_with_theme(None, Some(name)).expect("theme preset loads");
        if seen.insert(format!("{config:?}")) {
            out.push((name.to_string(), config));
        }
    }
    assert_eq!(out.len(), DISTINCT_THEMES, "theme presets changed");
    out
}

/// How a variant changes a theme's base config, and the explicit dimensions.
#[derive(Clone)]
enum Tweak {
    None,
    FastTextMetrics,
    Spacing,
    AspectRatio,
    NoMaxWidth,
    ConfigFile(&'static str),
    Dimensions,
}

struct Variant {
    name: String,
    tweak: Tweak,
}

/// The real config files of D2's corpus that load and change the config for
/// at least one theme (the others load as the theme preset itself).
fn config_files(themes: &[(String, Config)]) -> (Vec<&'static str>, Vec<String>) {
    let mut used = Vec::new();
    let mut dropped = Vec::new();
    for rel in corpus::REAL_JSON_FILES {
        let path = root().join(rel);
        let mut changes = false;
        let mut loads = true;
        for (name, base) in themes {
            match load_config_with_theme(Some(&path), Some(name)) {
                Ok(config) => changes |= format!("{config:?}") != format!("{base:?}"),
                Err(_) => loads = false,
            }
        }
        if loads && changes {
            used.push(*rel);
        } else {
            dropped.push(format!(
                "{rel}: {}",
                if loads {
                    "loads as the theme preset"
                } else {
                    "does not load"
                }
            ));
        }
    }
    (used, dropped)
}

fn variants(config_files: &[&'static str]) -> Vec<Variant> {
    let mut out = vec![
        Variant {
            name: "default".to_string(),
            tweak: Tweak::None,
        },
        Variant {
            name: "fast-text".to_string(),
            tweak: Tweak::FastTextMetrics,
        },
        Variant {
            name: "spacing".to_string(),
            tweak: Tweak::Spacing,
        },
        Variant {
            name: "aspect-ratio".to_string(),
            tweak: Tweak::AspectRatio,
        },
        Variant {
            name: "no-max-width".to_string(),
            tweak: Tweak::NoMaxWidth,
        },
    ];
    for rel in config_files {
        let stem = Path::new(rel)
            .file_stem()
            .expect("file stem")
            .to_string_lossy()
            .into_owned();
        out.push(Variant {
            name: format!("config-{stem}"),
            tweak: Tweak::ConfigFile(rel),
        });
    }
    out.push(Variant {
        name: "dimensions".to_string(),
        tweak: Tweak::Dimensions,
    });
    out
}

/// The config and explicit dimensions for one (theme, variant), with the
/// overrides `mmdr` applies after loading.
fn resolve(theme: &(String, Config), tweak: &Tweak) -> (Config, Option<(f32, f32)>) {
    let mut config = theme.1.clone();
    let mut dimensions = None;
    match tweak {
        Tweak::None => {}
        Tweak::FastTextMetrics => config.layout.fast_text_metrics = true,
        Tweak::Spacing => {
            config.layout.node_spacing = 73.0;
            config.layout.rank_spacing = 91.0;
        }
        Tweak::AspectRatio => config.layout.preferred_aspect_ratio = Some(16.0 / 9.0),
        Tweak::NoMaxWidth => {
            config.layout.c4.use_max_width = false;
            config.layout.gitgraph.use_max_width = false;
            config.layout.mindmap.use_max_width = false;
            config.layout.pie.use_max_width = false;
        }
        Tweak::ConfigFile(rel) => {
            config = load_config_with_theme(Some(&root().join(rel)), Some(&theme.0))
                .expect("config file loads");
        }
        Tweak::Dimensions => dimensions = Some(EXPLICIT_DIMENSIONS),
    }
    (config, dimensions)
}

/// [`render`], with a panic recorded as the output.
fn render_caught(source: &str, config: &Config, dimensions: Option<(f32, f32)>) -> String {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        render(source, config, dimensions)
    }))
    .unwrap_or_else(|payload| {
        let message = payload
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default();
        format!("panic: {message}\n")
    })
}

/// Parse, merge the init directive, lay out and draw, as `mmdr` does.
fn render(source: &str, config: &Config, dimensions: Option<(f32, f32)>) -> String {
    let parsed = match maccha::__internal::parse_mermaid(source) {
        Ok(parsed) => parsed,
        Err(err) => return format!("parse error: {err:#}\n"),
    };
    let mut config = config.clone();
    if let Some(init) = parsed.init_config {
        config = maccha::__internal::merge_init_config(config, init);
    }
    let layout = maccha::__internal::compute_layout(&parsed.graph, &config.theme, &config.layout);
    maccha::__internal::render::render_svg_with_dimensions(
        &layout,
        &config.theme,
        &config.layout,
        dimensions,
    )
}

struct Corpus {
    fixtures: Vec<String>,
    themes: Vec<(String, Config)>,
    variants: Vec<Variant>,
    dropped_configs: Vec<String>,
}

fn build() -> Corpus {
    let themes = themes();
    let (files, dropped_configs) = config_files(&themes);
    Corpus {
        fixtures: fixtures(),
        variants: variants(&files),
        themes,
        dropped_configs,
    }
}

fn file_name(fixture: &str, theme: &str, variant: &str) -> String {
    let stem = fixture.strip_suffix(".mmd").unwrap_or(fixture);
    format!("{}__{theme}__{variant}.svg", stem.replace('/', "~"))
}

/// Render the whole corpus: `(file name, (fixture, theme, variant) indices, svg)`,
/// sorted by file name. Fixtures are spread over threads (each with its own
/// font scope); the caches they share are memoisation only.
fn render_all(corpus: &Corpus) -> Vec<(String, [usize; 3], String)> {
    let default_fonts = FontSet::default_set();
    let test_fonts = test_font_set();
    let threads = std::thread::available_parallelism().map_or(4, usize::from);
    let mut out: Vec<(String, [usize; 3], String)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|worker| {
                let (default_fonts, test_fonts) = (&default_fonts, &test_fonts);
                scope.spawn(move || {
                    let mut out = Vec::new();
                    for (f, fixture) in corpus.fixtures.iter().enumerate() {
                        if f % threads != worker {
                            continue;
                        }
                        render_fixture(corpus, f, fixture, default_fonts, test_fonts, &mut out);
                    }
                    out
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().expect("render worker"))
            .collect()
    });
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn render_fixture(
    corpus: &Corpus,
    f: usize,
    fixture: &str,
    default_fonts: &Arc<FontSet>,
    test_fonts: &Arc<FontSet>,
    out: &mut Vec<(String, [usize; 3], String)>,
) {
    let source = std::fs::read_to_string(root().join(fixture)).expect("read fixture");
    let fonts = if fixture.starts_with(I18N_DIR) {
        test_fonts
    } else {
        default_fonts
    };
    for (t, theme) in corpus.themes.iter().enumerate() {
        for (v, variant) in corpus.variants.iter().enumerate() {
            let (config, dimensions) = resolve(theme, &variant.tweak);
            let (svg, _warnings) = with_font_set(Arc::clone(fonts), || {
                render_caught(&source, &config, dimensions)
            });
            out.push((file_name(fixture, &theme.0, &variant.name), [f, t, v], svg));
        }
    }
}

/// Every option variant must change the output of at least one (fixture,
/// theme) against the default variant, and every theme must change at least
/// one fixture against the first theme: a variant that changes nothing is
/// probably not applied.
fn assert_sensitive(corpus: &Corpus, renders: &[(String, [usize; 3], String)]) -> String {
    let by_key: BTreeMap<[usize; 3], &String> =
        renders.iter().map(|(_, key, svg)| (*key, svg)).collect();
    let mut report = String::new();
    let mut inert = Vec::new();
    for (v, variant) in corpus.variants.iter().enumerate().skip(1) {
        let changed = by_key
            .iter()
            .filter(|([_, _, kv], _)| *kv == v)
            .filter(|([f, t, _], svg)| **svg != by_key[&[*f, *t, 0]])
            .count();
        report.push_str(&format!(
            "variant {}: {changed} of {} renders differ from default\n",
            variant.name,
            corpus.fixtures.len() * corpus.themes.len()
        ));
        if changed == 0 {
            inert.push(variant.name.clone());
        }
    }
    for (t, theme) in corpus.themes.iter().enumerate().skip(1) {
        let changed = (0..corpus.fixtures.len())
            .filter(|f| by_key[&[*f, t, 0]] != by_key[&[*f, 0, 0]])
            .count();
        report.push_str(&format!(
            "theme {}: {changed} of {} fixtures differ from theme {}\n",
            theme.0,
            corpus.fixtures.len(),
            corpus.themes[0].0
        ));
        if changed == 0 {
            inert.push(format!("theme {}", theme.0));
        }
    }
    assert!(inert.is_empty(), "inert variants or themes: {inert:#?}");
    report
}

fn summary(corpus: &Corpus, renders: &[(String, [usize; 3], String)], sensitivity: &str) -> String {
    let i18n = corpus
        .fixtures
        .iter()
        .filter(|f| f.starts_with(I18N_DIR))
        .count();
    let mut out = format!(
        "inputs: {} ({} fixtures x {} themes x {} variants)\nfixtures: {} ({} i18n, test fonts)\nthemes: {}\nvariants: {}\n",
        corpus.fixtures.len() * corpus.themes.len() * corpus.variants.len(),
        corpus.fixtures.len(),
        corpus.themes.len(),
        corpus.variants.len(),
        corpus.fixtures.len(),
        i18n,
        corpus
            .themes
            .iter()
            .map(|t| t.0.as_str())
            .collect::<Vec<_>>()
            .join(", "),
        corpus
            .variants
            .iter()
            .map(|v| v.name.as_str())
            .collect::<Vec<_>>()
            .join(", "),
    );
    let panics = renders
        .iter()
        .filter(|(_, _, svg)| svg.starts_with("panic: "))
        .count();
    let parse_errors = renders
        .iter()
        .filter(|(_, _, svg)| svg.starts_with("parse error: "))
        .count();
    out.push_str(&format!(
        "outputs that are a panic: {panics}, a parse error: {parse_errors}\n"
    ));
    for line in &corpus.dropped_configs {
        out.push_str(&format!("config file not used: {line}\n"));
    }
    out.push_str(sensitivity);
    out
}

#[test]
#[ignore = "run with MACCHA_RENDER_GOLDEN=record"]
fn render_golden_record() {
    if mode() != "record" {
        eprintln!("skipping: {ENV}=check");
        return;
    }
    let corpus = build();
    let renders = render_all(&corpus);
    let sensitivity = assert_sensitive(&corpus, &renders);
    let dir = golden_dir();
    if dir.exists() {
        std::fs::remove_dir_all(&dir).expect("clear golden dir");
    }
    std::fs::create_dir_all(&dir).expect("create golden dir");
    for (name, _, svg) in &renders {
        std::fs::write(dir.join(name), svg).expect("write golden file");
    }
    let report = summary(&corpus, &renders, &sensitivity);
    std::fs::write(
        dir.parent().unwrap().join("render-golden-corpus.txt"),
        &report,
    )
    .expect("write corpus report");
    eprintln!(
        "{report}recorded {} inputs into {}",
        renders.len(),
        dir.display()
    );
}

#[test]
#[ignore = "run with MACCHA_RENDER_GOLDEN=check"]
fn render_refactor_matches_golden() {
    if mode() != "check" {
        eprintln!("skipping: {ENV}=record");
        return;
    }
    let corpus = build();
    let renders = render_all(&corpus);
    let sensitivity = assert_sensitive(&corpus, &renders);
    let dir = golden_dir();
    let recorded: BTreeSet<String> = std::fs::read_dir(&dir)
        .unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()))
        .map(|entry| {
            entry
                .expect("dir entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let mut expected = BTreeSet::new();
    let mut mismatches = Vec::new();
    let mut missing = Vec::new();
    for (name, _, svg) in &renders {
        expected.insert(name.clone());
        match std::fs::read_to_string(dir.join(name)) {
            Ok(golden)
                if element_groups::strip_css_hooks(&golden)
                    == element_groups::strip_css_hooks(&element_groups::strip(svg)) => {}
            Ok(_) => mismatches.push(name.clone()),
            Err(_) => missing.push(name.clone()),
        }
    }
    let extra: Vec<&String> = recorded.difference(&expected).collect();
    assert!(
        mismatches.is_empty() && missing.is_empty() && extra.is_empty(),
        "render golden check failed\nmismatching ({}): {mismatches:#?}\nmissing ({}): {missing:#?}\nextra ({}): {extra:#?}",
        mismatches.len(),
        missing.len(),
        extra.len()
    );
    eprintln!(
        "{}render golden: {} inputs, all byte-identical to {}",
        summary(&corpus, &renders, &sensitivity),
        renders.len(),
        dir.display()
    );
}

/// Always-on guard: the corpus builds, its file names are unique, and every
/// option variant resolves for every theme.
#[test]
fn render_golden_corpus_builds() {
    let corpus = build();
    assert!(
        corpus.fixtures.iter().any(|f| f.starts_with(I18N_DIR))
            && corpus.fixtures.iter().any(|f| !f.starts_with(I18N_DIR)),
        "corpus has no ASCII or no i18n fixtures"
    );
    assert!(
        corpus
            .variants
            .iter()
            .any(|v| matches!(v.tweak, Tweak::ConfigFile(_))),
        "no real config file is used"
    );
    let mut names = BTreeSet::new();
    for fixture in &corpus.fixtures {
        for theme in &corpus.themes {
            for variant in &corpus.variants {
                resolve(theme, &variant.tweak);
                assert!(
                    names.insert(file_name(fixture, &theme.0, &variant.name)),
                    "duplicate golden file name for {fixture} {} {}",
                    theme.0,
                    variant.name
                );
            }
        }
    }
}
