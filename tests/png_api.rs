//! `render_png` draws the PNG `mmdr -e png` writes, plus a scale factor.

#![cfg(feature = "png")]

use std::fs;
use std::path::PathBuf;

use mermaidrs::__internal::config::{load_config_with_theme, merge_init_config};
use mermaidrs::__internal::layout::compute_layout;
use mermaidrs::__internal::parse_mermaid;
use mermaidrs::__internal::render::{render_svg_with_dimensions, write_output_png};
use mermaidrs::{Error, PngOptions, RenderOptions, Theme, render_png};

const DARK_INIT: &str = "%%{init: {\"theme\": \"dark\"}}%%\nflowchart LR\n  A[Start] --> B[End]\n";

fn repo_path(rel: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(rel)
}

fn fixture(rel: &str) -> String {
    fs::read_to_string(repo_path(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The bytes `mmdr -i <src> -e png -o <file>` writes with no other flags: the
/// CLI's pipeline (`Config::default()`, the `%%{init}%%` merge, the natural
/// size) with `write_output_png`.
fn mmdr_png(name: &str, src: &str) -> Vec<u8> {
    let mut config = load_config_with_theme(None, None).unwrap();
    config.render.width = 1200.0;
    config.render.height = 800.0;
    let parsed = parse_mermaid(src).unwrap();
    if let Some(init) = parsed.init_config {
        config = merge_init_config(config, init);
    }
    let layout = compute_layout(&parsed.graph, &config.theme, &config.layout);
    let svg = render_svg_with_dimensions(&layout, &config.theme, &config.layout, None);
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("png_api_{name}.png"));
    write_output_png(&svg, &path, &config.render, &config.theme).unwrap();
    fs::read(&path).unwrap()
}

/// `(width, height)` from the IHDR chunk.
fn ihdr_size(png: &[u8]) -> (u32, u32) {
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
    assert_eq!(&png[12..16], b"IHDR");
    let be = |at: usize| u32::from_be_bytes(png[at..at + 4].try_into().unwrap());
    (be(16), be(20))
}

#[test]
fn render_png_matches_mmdr_png_bytes() {
    let cases = [
        ("flowchart", fixture("tests/fixtures/flowchart/basic.mmd")),
        ("sequence", fixture("tests/fixtures/sequence/basic.mmd")),
        ("pie", fixture("tests/fixtures/pie/basic.mmd")),
        ("khmer", fixture("tests/i18n/fixtures/km/flowchart.mmd")),
        ("dark_init", DARK_INIT.to_string()),
    ];
    for (name, src) in cases {
        // `mmdr` with no `-t` draws with the classic Mermaid theme.
        let got = render_png(
            &src,
            RenderOptions::mermaid_default(),
            PngOptions::default(),
        )
        .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert!(
            got == mmdr_png(name, &src),
            "{name}: render_png differs from the mmdr PNG"
        );
    }
}

#[test]
fn render_png_scale_doubles_dimensions() {
    let src = fixture("tests/fixtures/flowchart/basic.mmd");
    let render = |scale| {
        let png = render_png(
            &src,
            RenderOptions::default(),
            PngOptions::default().with_scale(scale),
        )
        .unwrap();
        ihdr_size(&png)
    };
    let (w1, h1) = render(1.0);
    let (w2, h2) = render(2.0);
    assert_eq!((w2, h2), (w1 * 2, h1 * 2));
}

#[test]
fn render_png_huge_scale_is_an_error() {
    // 1e6 asks for a ~10^8 x 10^8 pixel image; that must be an error, not an
    // allocator abort.
    let result = render_png(
        "flowchart LR; A-->B",
        RenderOptions::default(),
        PngOptions::default().with_scale(1e6),
    );
    match result {
        Err(Error::Png(e)) => {
            let message = e.to_string();
            assert!(
                message.contains("134217728"),
                "names the area limit: {message}"
            );
        }
        other => panic!("expected Error::Png, got {other:?}"),
    }
}

#[test]
fn render_png_scale_at_limit_edge() {
    // `flowchart LR; A-->B` is 193 x 75 px at scale 1, so the 2^27 px limit
    // lands between scale 96 (18528 x 7200 = 133.4 Mpx) and 97 (18721 x 7275 =
    // 136.2 Mpx). Scale 97 is refused with the size in the message. A success
    // right under the limit costs ~20 s and 1 GB, so the passing side of the
    // edge is pinned on the size check itself, in `render::png`'s unit tests
    // (`pixel_size_limits_are_exact`), and ordinary scales render in
    // `render_png_scale_doubles_dimensions`.
    let result = render_png(
        "flowchart LR; A-->B",
        RenderOptions::default(),
        PngOptions::default().with_scale(97.0),
    );
    match result {
        Err(Error::Png(e)) => {
            let message = e.to_string();
            assert!(message.contains("18721x7275"), "names the size: {message}");
        }
        other => panic!("expected Error::Png, got {other:?}"),
    }
}

#[test]
fn render_png_flowchart_large_scale_2_succeeds() {
    // About 60600 x 2050 px at scale 2 is under the 2^27 pixel limit, so only the
    // area matters: there is no per-side limit.
    let src = fixture("benches/fixtures/flowchart_large.mmd");
    let render = |scale| {
        let png = render_png(
            &src,
            RenderOptions::default(),
            PngOptions::default().with_scale(scale),
        )
        .unwrap_or_else(|e| panic!("scale {scale}: {e}"));
        ihdr_size(&png)
    };
    let (w1, h1) = render(1.0);
    let (w2, h2) = render(2.0);
    assert_eq!((w2, h2), (w1 * 2, h1 * 2));
}

#[test]
fn render_png_rejects_bad_scale() {
    for scale in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let result = render_png(
            "flowchart LR; A-->B",
            RenderOptions::default(),
            PngOptions::default().with_scale(scale),
        );
        assert!(
            matches!(result, Err(Error::Png(_))),
            "scale {scale}: expected Error::Png, got {result:?}"
        );
    }
}

#[test]
fn dark_theme_png_has_dark_background() {
    let png = render_png(DARK_INIT, RenderOptions::default(), PngOptions::default()).unwrap();
    let pixmap = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
    let pixel = pixmap.pixel(0, 0).unwrap();
    let dark = Theme::from_name("dark").unwrap().background;
    let hex = dark.trim_start_matches('#');
    let channel = |at: usize| u8::from_str_radix(&hex[at..at + 2], 16).unwrap();
    assert_eq!(
        (pixel.red(), pixel.green(), pixel.blue(), pixel.alpha()),
        (channel(0), channel(2), channel(4), 255),
        "dark background {dark}"
    );
}

#[test]
fn render_png_background_override() {
    let png = render_png(
        "flowchart LR; A-->B",
        RenderOptions::default(),
        PngOptions::default().with_background("#ff0000"),
    )
    .unwrap();
    let pixel = resvg::tiny_skia::Pixmap::decode_png(&png)
        .unwrap()
        .pixel(0, 0)
        .unwrap();
    assert_eq!((pixel.red(), pixel.green(), pixel.blue()), (255, 0, 0));
}
