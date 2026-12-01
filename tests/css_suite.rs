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
