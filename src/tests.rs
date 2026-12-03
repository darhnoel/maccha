//! Tests of the public render entry points in `lib.rs`.

use super::*;
use crate::pipeline::render_with_timing;

fn parse_svg_attr(svg: &str, attr: &str) -> Option<f32> {
    let marker = format!("{attr}=\"");
    let start = svg.find(&marker)? + marker.len();
    let end = svg[start..].find('"')? + start;
    svg[start..end].parse::<f32>().ok()
}

fn parse_viewbox_ratio(svg: &str) -> Option<f32> {
    let marker = "viewBox=\"";
    let start = svg.find(marker)? + marker.len();
    let end = svg[start..].find('"')? + start;
    let parts: Vec<&str> = svg[start..end]
        .split(|ch: char| ch.is_ascii_whitespace() || ch == ',')
        .filter(|part| !part.is_empty())
        .collect();
    if parts.len() < 4 {
        return None;
    }
    let width = parts[2].parse::<f32>().ok()?;
    let height = parts[3].parse::<f32>().ok()?;
    if width <= 0.0 || height <= 0.0 {
        return None;
    }
    Some(width / height)
}

fn noto_sans_only() -> Arc<FontSet> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fonts/NotoSans");
    Arc::new(
        FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .add_font_dir(dir)
            .sans_serif_family("Noto Sans")
            .build(),
    )
}

fn no_fonts() -> Arc<FontSet> {
    Arc::new(
        FontSet::builder()
            .system_fonts(false)
            .bundled_fonts(false)
            .build(),
    )
}

#[test]
fn entry_points_measure_with_the_options_font_set() {
    let input = "flowchart LR; A[A fairly long label to measure] --> B";
    let with = |fonts| RenderOptions::default().with_fonts(fonts);
    let noto = measure(input, with(noto_sans_only())).unwrap();
    let bare = measure(input, with(no_fonts())).unwrap();
    assert_ne!(noto.width, bare.width, "the font set must reach layout");
    assert_eq!(
        measure(input, with(noto_sans_only())).unwrap().width,
        noto.width,
        "a set measures deterministically"
    );
    let output = render_with_warnings(input, with(noto_sans_only())).unwrap();
    assert!(output.svg.contains("<svg") && output.warnings.is_empty());
    let svg = render_with_options(input, with(noto_sans_only())).unwrap();
    assert_eq!(svg, output.svg);
    assert_eq!(render_strict(input, with(noto_sans_only())).unwrap(), svg);
    let timed = render_with_timing(input, with(noto_sans_only())).unwrap();
    assert_eq!(timed.svg, svg);
}

#[test]
fn an_enclosing_scope_receives_the_render_warnings() {
    let input = "flowchart LR; A[\"សួស្តី\"]-->B[\"សួស្តី\"]";
    let khmer = |warnings: &[RenderWarning]| {
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(matches!(
            &warnings[0],
            RenderWarning::MissingGlyphs { script, .. } if script == "Khmer"
        ));
    };
    let (svg, warnings) = with_font_set(noto_sans_only(), || {
        render_with_options(input, RenderOptions::default())
    });
    assert!(svg.unwrap().contains("<svg"));
    khmer(&warnings);
    let (output, outer) = with_font_set(noto_sans_only(), || {
        render_with_warnings(input, RenderOptions::default()).unwrap()
    });
    khmer(&output.warnings);
    assert_eq!(outer, output.warnings, "the inner caller keeps them too");
}

#[test]
fn strict_fonts_turns_scope_warnings_into_an_error() {
    let warning = RenderWarning::MissingGlyphs {
        text: "សួស្តី".into(),
        script: "Khmer".into(),
        element_id: None,
    };
    let record = || {
        text::scope::record_warning(warning.clone());
        Ok::<_, Error>("svg")
    };
    let (value, warnings) = in_font_scope(None, false, record).unwrap();
    assert_eq!((value, warnings), ("svg", vec![warning.clone()]));

    let err = in_font_scope(None, true, record).unwrap_err();
    let Error::MissingGlyphs(err) = err else {
        panic!("expected MissingGlyphs, got {err:?}");
    };
    assert_eq!(err.warnings, vec![warning.clone()]);

    let parse_err = in_font_scope(None, true, || {
        text::scope::record_warning(warning.clone());
        Ok::<_, ParseError>(())
    })
    .unwrap_err();
    assert!(matches!(parse_err, ParseError::MissingGlyphs(_)));

    let clean = in_font_scope(None, true, || Ok::<_, Error>(1)).unwrap();
    assert_eq!(clean, (1, vec![]));
}

#[test]
fn test_render_simple() {
    let svg = render("flowchart LR; A-->B").unwrap();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("</svg>"));
}

#[test]
fn test_render_with_options() {
    let opts = RenderOptions::modern().with_node_spacing(100.0);
    let svg = render_with_options("flowchart TD; X-->Y", opts).unwrap();
    assert!(svg.contains("<svg"));
}

#[test]
fn test_measure_matches_rendered_svg_dimensions() {
    let input = "flowchart LR; A-->B-->C";
    let opts = RenderOptions::default().with_preferred_aspect_ratio_parts(16.0, 9.0);
    let measured = measure(input, opts.clone()).unwrap();
    let svg = render_with_options(input, opts).unwrap();
    let width = parse_svg_attr(&svg, "width").expect("width");
    let height = parse_svg_attr(&svg, "height").expect("height");

    assert!((measured.width - width).abs() < 0.001);
    assert!((measured.height - height).abs() < 0.001);
    assert!((measured.aspect_ratio() - (16.0 / 9.0)).abs() < 0.001);
}

#[test]
fn test_measure_with_dimensions_reports_output_canvas_and_viewbox() {
    let measured = measure_with_dimensions(
        "flowchart TD; A-->B",
        RenderOptions::default(),
        Some((1400.0, 900.0)),
    )
    .unwrap();

    assert_eq!(measured.width, 1400.0);
    assert_eq!(measured.height, 900.0);
    assert!(measured.viewbox_width > 0.0);
    assert!(measured.viewbox_height > 0.0);
}

#[test]
fn test_render_with_timing() {
    let result = render_with_timing("flowchart LR; A-->B-->C", RenderOptions::default()).unwrap();
    assert!(result.svg.contains("<svg"));
    assert!(result.total_us() > 0);
}

#[test]
fn test_class_diagram() {
    let svg = render(
        r#"classDiagram
            Animal <|-- Duck
            Animal: +int age
            Duck: +swim()"#,
    )
    .unwrap();
    assert!(svg.contains("<svg"));
}

#[test]
fn test_sequence_diagram() {
    let svg = render(
        r#"sequenceDiagram
            Alice->>Bob: Hello
            Bob-->>Alice: Hi"#,
    )
    .unwrap();
    assert!(svg.contains("<svg"));
}

#[test]
fn test_state_diagram() {
    let svg = render(
        r#"stateDiagram-v2
            [*] --> Active
            Active --> [*]"#,
    )
    .unwrap();
    assert!(svg.contains("<svg"));
}

#[test]
fn test_pie_diagram() {
    let svg = render(
        r#"pie showData
            title Pets
            "Dogs" : 10
            Cats : 5"#,
    )
    .unwrap();
    assert!(svg.contains("<svg"));
    assert!(svg.contains("Dogs"));
    assert!(!svg.contains("Syntax error in text"));
}

#[test]
fn test_preferred_aspect_ratio_applies_to_svg_dimensions() {
    let opts = RenderOptions::default().with_preferred_aspect_ratio_parts(16.0, 9.0);
    let svg = render_with_options("flowchart LR; A-->B-->C", opts).unwrap();
    let width = parse_svg_attr(&svg, "width").expect("width");
    let height = parse_svg_attr(&svg, "height").expect("height");
    let ratio = width / height;
    assert!((ratio - (16.0 / 9.0)).abs() < 0.001);
}

#[test]
fn test_preferred_aspect_ratio_rebalances_viewbox_layout() {
    let input = "flowchart LR; A-->B-->C-->D-->E";
    let base_svg = render(input).unwrap();
    let base_ratio = parse_viewbox_ratio(&base_svg).expect("base viewBox ratio");

    let target_ratio = 1.0;
    let opts = RenderOptions::default().with_preferred_aspect_ratio(target_ratio);
    let tuned_svg = render_with_options(input, opts).unwrap();
    let tuned_ratio = parse_viewbox_ratio(&tuned_svg).expect("tuned viewBox ratio");

    assert!(
        (tuned_ratio - target_ratio).abs() + 0.01 < (base_ratio - target_ratio).abs(),
        "expected preferred ratio to move viewBox ratio toward target (base={base_ratio:.3}, tuned={tuned_ratio:.3})"
    );
    assert!(
        (tuned_ratio - target_ratio).abs() < 0.05,
        "expected preferred ratio to closely match target for simple flowcharts (target={target_ratio:.3}, got={tuned_ratio:.3})"
    );
}

#[test]
fn test_init_directive_theme_applies_to_render() {
    let plain = render("flowchart LR; A-->B").unwrap();
    let themed = render("%%{init: {'theme': 'dark'}}%%\nflowchart LR; A-->B").unwrap();
    assert_ne!(
        plain, themed,
        "init theme directive should change library render output"
    );
}

#[test]
fn test_init_directive_theme_variables_apply_to_render() {
    let svg =
        render("%%{init: {'themeVariables': {'primaryColor': '#123456'}}}%%\nflowchart LR; A-->B")
            .unwrap();
    assert!(
        svg.contains("#123456"),
        "init themeVariables.primaryColor should appear in library render output"
    );
}

#[test]
fn test_init_directive_applies_via_render_with_options_strict_and_measure() {
    let input = "%%{init: {'themeVariables': {'primaryColor': '#abc123'}}}%%\nflowchart LR; A-->B";
    let with_options = render_with_options(input, RenderOptions::default()).unwrap();
    assert!(with_options.contains("#abc123"));

    let strict = render_strict(input, RenderOptions::default()).unwrap();
    assert!(strict.contains("#abc123"));

    let timed = render_with_timing(input, RenderOptions::default()).unwrap();
    assert!(timed.svg.contains("#abc123"));

    // measure() should honor init-driven layout config (pie height changes size).
    let base = measure("pie\n \"A\" : 1\n \"B\" : 2", RenderOptions::default()).unwrap();
    let taller = measure(
        "%%{init: {'pie': {'height': 720}}}%%\npie\n \"A\" : 1\n \"B\" : 2",
        RenderOptions::default(),
    )
    .unwrap();
    assert!(
        taller.height > base.height,
        "init pie.height should grow measured output (base={}, taller={})",
        base.height,
        taller.height
    );
}

#[test]
fn test_init_directive_overrides_explicit_options() {
    // Documented contract: init directives win over RenderOptions,
    // matching mermaid.js where init overrides site config.
    let input = "%%{init: {'themeVariables': {'primaryColor': '#fedcba'}}}%%\nflowchart LR; A-->B";
    let opts = RenderOptions::mermaid_default();
    let svg = render_with_options(input, opts).unwrap();
    assert!(
        svg.contains("#fedcba"),
        "init themeVariables should override the explicitly passed theme"
    );
}

#[test]
fn test_pie_init_text_position_applies_to_library_render() {
    let base = render(
        r#"pie
            title Pets
            "Dogs" : 10
            "Cats" : 5"#,
    )
    .unwrap();
    let moved = render(
        r#"%%{init: {'pie': {'textPosition': 0.5}}}%%
pie
            title Pets
            "Dogs" : 10
            "Cats" : 5"#,
    )
    .unwrap();
    assert_ne!(
        base, moved,
        "pie init textPosition should change library render output"
    );
}

#[test]
fn test_preferred_aspect_ratio_handles_tall_targets() {
    let input = "flowchart LR; A-->B-->C-->D-->E";
    let target_ratio = 9.0 / 16.0;
    let opts = RenderOptions::default().with_preferred_aspect_ratio(target_ratio);
    let tuned_svg = render_with_options(input, opts).unwrap();
    let tuned_ratio = parse_viewbox_ratio(&tuned_svg).expect("tuned viewBox ratio");
    assert!(
        (tuned_ratio - target_ratio).abs() < 0.05,
        "expected tall preferred ratio to be respected (target={target_ratio:.3}, got={tuned_ratio:.3})"
    );
}
