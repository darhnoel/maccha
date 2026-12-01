//! CSS behaviour of the SVG: user styles, `themeCSS`, and the class contract.

use maccha::render;

/// The first open tag named `tag` that contains `needle`.
fn tag_with<'a>(svg: &'a str, tag: &str, needle: &str) -> &'a str {
    let open = format!("<{tag} ");
    svg.match_indices(&open)
        .map(|(start, _)| &svg[start..start + svg[start..].find('>').unwrap() + 1])
        .find(|t| t.contains(needle))
        .unwrap_or_else(|| panic!("no <{tag}> containing {needle}"))
}

#[test]
fn classdef_and_style_get_important_styles() {
    let svg = render(
        "flowchart LR\nA-->B:::hot\nclassDef hot fill:#f96,stroke:#333\nstyle A fill:#bbf\nlinkStyle 0 stroke:#f00",
    )
    .unwrap();
    let hot = tag_with(&svg, "rect", "fill=\"#f96\"");
    assert!(
        hot.contains(r#" style="fill:#f96 !important;stroke:#333 !important""#),
        "{hot}"
    );
    let a = tag_with(&svg, "rect", "fill=\"#bbf\"");
    assert!(a.contains(r#" style="fill:#bbf !important""#), "{a}");
    let edge = tag_with(&svg, "path", "class=\"edgePath");
    assert!(
        edge.contains(r#" style="stroke:#f00 !important""#),
        "{edge}"
    );
}

#[test]
fn text_and_cluster_styles_are_important_too() {
    let svg = render(
        "flowchart LR\nsubgraph S[Group]\nA[a]\nend\nstyle A color:#0a0\nstyle S fill:#eef,stroke:#00f",
    )
    .unwrap();
    let label = tag_with(&svg, "text", "class=\"nodeLabel\"");
    assert!(
        label.contains(r#" style="fill:#0a0 !important""#),
        "{label}"
    );
    let cluster = tag_with(&svg, "rect", "fill=\"#eef\"");
    assert!(
        cluster.contains(r#" style="fill:#eef !important;stroke:#00f !important""#),
        "{cluster}"
    );
}

#[test]
fn plain_diagram_has_no_important_style() {
    for source in [
        "flowchart LR\nA-->B",
        "mindmap\n  root((Root))\n    A\n    B",
        "stateDiagram-v2\n[*] --> A\nstate B {\nA --> C\n}",
        "requirementDiagram\nrequirement r {\nid: 1\n}\nelement e {\ntype: x\n}\ne - satisfies -> r",
    ] {
        let svg = render(source).unwrap();
        assert!(!svg.contains("!important"), "{source}");
    }
}

#[test]
fn no_element_has_two_style_attributes() {
    let svg = render(
        "flowchart LR\nA-->B:::hot\nclassDef hot fill:#f96,stroke:#333,color:#fff,stroke-width:4px,stroke-dasharray:5 5\nlinkStyle default stroke:#f00,stroke-width:3px",
    )
    .unwrap();
    for tag in svg.split('<').skip(1) {
        let tag = tag.split('>').next().unwrap();
        assert!(tag.matches(" style=\"").count() <= 1, "{tag}");
        assert!(tag.matches(" class=\"").count() <= 1, "{tag}");
    }
}

// ---- themeCSS ----

use maccha::__internal::config::load_config_from_str;
use maccha::{RenderOptions, render_with_options};

const HOT: &str = "flowchart LR\nA[a]-->B[b]:::hot\nclassDef hot fill:#ff9966";
const CSS: &str = ".node rect{fill:#000000}";

fn with_css(css: &str) -> RenderOptions {
    let mut options = RenderOptions::default();
    options.theme.theme_css = Some(css.to_string());
    options
}

/// The `mmdr-css-…` class on the root, if any.
fn scope_of(svg: &str) -> Option<String> {
    let root = &svg[..svg.find('>').unwrap()];
    let class = root.split(" class=\"").nth(1)?.split('"').next()?;
    class
        .split(' ')
        .find(|token| token.starts_with("mmdr-css-"))
        .map(str::to_string)
}

#[test]
fn no_theme_css_means_no_style_block() {
    let svg = render(HOT).unwrap();
    assert!(!svg.contains("<style"));
    assert!(!svg.contains("mmdr-css-"));
    // Empty or blank CSS is no CSS.
    for blank in ["", "  \n"] {
        let svg = render_with_options(HOT, with_css(blank)).unwrap();
        assert!(!svg.contains("<style"), "{blank:?}");
        assert!(!svg.contains("mmdr-css-"), "{blank:?}");
    }
}

#[test]
fn theme_css_is_scoped_and_emitted_first() {
    let svg = render_with_options(HOT, with_css(CSS)).unwrap();
    let scope = scope_of(&svg).expect("a scope class on the root");
    assert_eq!(scope.len(), "mmdr-css-".len() + 8);
    let root_end = svg.find('>').unwrap() + 1;
    assert!(svg[..root_end].ends_with(&format!(" class=\"flowchart {scope}\">")));
    let style = format!("<style>.{scope} .node rect{{fill:#000000}}</style>");
    assert!(
        svg[root_end..].starts_with(&style),
        "{}",
        &svg[root_end..root_end + 120]
    );

    // A kind without a root class of its own gets the scope alone.
    let pie = render_with_options("pie\n\"a\": 1", with_css(CSS)).unwrap();
    let root_end = pie.find('>').unwrap() + 1;
    assert!(pie[..root_end].ends_with(&format!(" class=\"{scope}\">")));
}

#[test]
fn theme_css_is_escaped_and_round_trips() {
    let css = ".a>.b{fill:red}/* </style><script> & ]]> */";
    let svg = render_with_options(HOT, with_css(css)).unwrap();
    let scope = scope_of(&svg).unwrap();
    let doc = roxmltree::Document::parse(&svg).expect("well-formed SVG");
    let style = doc
        .descendants()
        .find(|node| node.has_tag_name("style"))
        .expect("a style element");
    assert_eq!(
        style.text().unwrap(),
        format!(".{scope} .a>.b{{fill:red}}/* </style><script> & ]]> */")
    );
    assert_eq!(
        doc.descendants()
            .filter(|n| n.has_tag_name("script"))
            .count(),
        0
    );
}

#[test]
fn different_css_gets_a_different_scope() {
    let scope = |css: &str| scope_of(&render_with_options(HOT, with_css(css)).unwrap()).unwrap();
    assert_eq!(scope(CSS), scope(CSS));
    assert_ne!(scope(CSS), scope(".node rect{fill:#111111}"));
}

#[test]
fn unbalanced_theme_css_is_not_written() {
    let svg = render_with_options(HOT, with_css(".a{fill:red")).unwrap();
    assert!(!svg.contains("<style"));
    assert!(!svg.contains("mmdr-css-"));
}

#[test]
fn config_json_theme_css_is_loaded() {
    let config = load_config_from_str(r#"{"themeCSS": ".a{x:1}"}"#, None).unwrap();
    assert_eq!(config.theme.theme_css.as_deref(), Some(".a{x:1}"));
    // The preset is applied first; the CSS survives it.
    let config = load_config_from_str(r#"{"theme": "dark", "themeCSS": ".a{x:1}"}"#, None).unwrap();
    assert_eq!(config.theme.theme_css.as_deref(), Some(".a{x:1}"));
    let config = load_config_from_str(r#"{"themeCSS": "  "}"#, None).unwrap();
    assert_eq!(config.theme.theme_css, None);
    let error = load_config_from_str(r#"{"themeCSS": ".a{"}"#, None).unwrap_err();
    assert!(
        error.to_string().contains("themeCSS has unbalanced braces"),
        "{error}"
    );
}

#[test]
fn directive_theme_css_applies_when_safe() {
    let source = format!("%%{{init: {{\"themeCSS\": \"{CSS}\"}}}}%%\n{HOT}");
    let svg = render(&source).unwrap();
    let scope = scope_of(&svg).expect("a scope class");
    assert!(svg.contains(&format!(
        "<style>.{scope} .node rect{{fill:#000000}}</style>"
    )));

    // A directive's CSS replaces the configured CSS, and survives a
    // directive theme preset.
    let source = format!("%%{{init: {{\"theme\": \"dark\", \"themeCSS\": \"{CSS}\"}}}}%%\n{HOT}");
    let svg = render_with_options(&source, with_css(".x{y:1}")).unwrap();
    assert!(svg.contains(".node rect{fill:#000000}"));
    assert!(!svg.contains(".x{y:1}"));
}

#[test]
fn directive_theme_css_is_dropped_when_unsafe() {
    for bad in [
        "@import url(http://x)",
        "a>b{x:1}",
        ".a{",
        ".a{background:url(http://x)}",
        ".a{background:u\\\\72l(http://x)}",
    ] {
        let source = format!("%%{{init: {{\"themeCSS\": \"{bad}\"}}}}%%\n{HOT}");
        let svg = render(&source).unwrap();
        assert!(!svg.contains("<style"), "{bad}");
        assert!(!svg.contains("mmdr-css-"), "{bad}");
        // The configured CSS stays when the directive's is refused.
        let svg = render_with_options(&source, with_css(CSS)).unwrap();
        assert!(svg.contains(".node rect{fill:#000000}"), "{bad}");
    }
    // A theme preset in a directive does not drop the configured CSS.
    let source = format!("%%{{init: {{\"theme\": \"dark\"}}}}%%\n{HOT}");
    let svg = render_with_options(&source, with_css(CSS)).unwrap();
    assert!(svg.contains(".node rect{fill:#000000}"));
}

#[cfg(feature = "png")]
mod png {
    use super::{CSS, HOT, with_css};
    use maccha::{PngOptions, RenderOptions, render_png, render_with_options};

    /// `(x, y, width, height)` of the shape in the wrapper of node `id`.
    fn node_box(svg: &str, id: &str) -> (f32, f32, f32, f32) {
        let wrapper = svg
            .find(&format!("data-mmdr-id=\"{id}\" data-mmdr-kind=\"node\""))
            .unwrap();
        let rect = &svg[wrapper..];
        let rect = &rect[rect.find("<rect ").unwrap()..];
        let attr = |name: &str| -> f32 {
            let value = rect.split(&format!(" {name}=\"")).nth(1).unwrap();
            value.split('"').next().unwrap().parse().unwrap()
        };
        (attr("x"), attr("y"), attr("width"), attr("height"))
    }

    /// The colour of the pixel a little inside the top-left corner of node
    /// `id` (clear of its label), as `#rrggbb`.
    fn node_pixel(options: RenderOptions, id: &str) -> String {
        let svg = render_with_options(HOT, options.clone()).unwrap();
        let (x, y, _, _) = node_box(&svg, id);
        let png = render_png(HOT, options, PngOptions::default()).unwrap();
        let pixmap = resvg::tiny_skia::Pixmap::decode_png(&png).unwrap();
        let pixel = pixmap.pixel((x + 6.0) as u32, (y + 6.0) as u32).unwrap();
        format!(
            "#{:02x}{:02x}{:02x}",
            pixel.red(),
            pixel.green(),
            pixel.blue()
        )
    }

    #[test]
    fn png_applies_theme_css_but_not_over_user_styles() {
        let plain = node_pixel(RenderOptions::default(), "A");
        assert_ne!(plain, "#000000");
        assert_eq!(node_pixel(RenderOptions::default(), "B"), "#ff9966");
        assert_eq!(node_pixel(with_css(CSS), "A"), "#000000");
        assert_eq!(node_pixel(with_css(CSS), "B"), "#ff9966");
    }

    #[test]
    fn png_ignores_unsupported_selectors() {
        let css = ".node:hover rect{fill:red}.node rect{fill:#000000}";
        assert_eq!(node_pixel(with_css(css), "A"), "#000000");
    }
}

#[test]
fn quotes_in_theme_css_are_written_as_they_are() {
    let css = ".a::after{content:\"x\"}";
    let svg = render_with_options(HOT, with_css(css)).unwrap();
    assert!(
        svg.contains("::after{content:\"x\"}</style>"),
        "{}",
        &svg[..400]
    );
}

#[test]
fn control_characters_in_theme_css_never_reach_the_svg() {
    // From a directive: refused.
    let source = format!("%%{{init: {{\"themeCSS\": \".a{{x:1}}\\u0001\"}}}}%%\n{HOT}");
    let svg = render(&source).unwrap();
    assert!(!svg.contains("<style"));
    // From the caller: the characters XML cannot hold are left out.
    let svg = render_with_options(HOT, with_css(".a{x:1}\u{1}\u{0}/*\u{b}*/")).unwrap();
    assert!(svg.contains(".a{x:1}/**/</style>"), "{:?}", &svg[..300]);
    roxmltree::Document::parse(&svg).expect("well-formed SVG");
}

#[test]
fn directive_css_cannot_style_the_page_around_the_diagram() {
    for bad in [
        "a{content:\\\"\\n}html{color:red}b{content:\\\"}",
        "@scope (body){*{position:fixed}}",
        "+ p{display:none}",
    ] {
        let source = format!("%%{{init: {{\"themeCSS\": \"{bad}\"}}}}%%\n{HOT}");
        let svg = render(&source).unwrap();
        assert!(
            !svg.contains("<style"),
            "{bad}: {}",
            &svg[..300.min(svg.len())]
        );
    }
}
