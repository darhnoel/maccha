//! The element wrappers and mermaid.js classes of the kinds with a renderer
//! of their own (the charts are in `chart_tests`).

use super::tests::{assert_follows_css_table, graph_of, has_class, svg_of, tags, wrappers};
use crate::element_ids::{ElementIds, ItemGroup};

const GANTT: &str = "gantt\ntitle Plan\ndateFormat YYYY-MM-DD\nsection Build\nDesign :d1, 2024-01-01, 5d\nCode :2024-01-06, 5d\nsection Ship\nRelease :milestone, r1, 2024-01-12, 0d";
const TIMELINE: &str = "timeline\ntitle History\nsection Early\n2002 : LinkedIn : Facebook\nsection Late\n2004 : Facebook";
const JOURNEY: &str = "journey\ntitle Day\nsection Morning\nWake: 3: Me\nWork: 5: Me, Cat\nsection Night\nSleep: 4: Me";

fn ids_of(source: &str) -> ElementIds {
    ElementIds::for_graph(&graph_of(source))
}

fn wrapper_ids(svg: &str, kind: &str) -> Vec<String> {
    wrappers(svg, kind).into_iter().map(|(id, _)| id).collect()
}

#[test]
fn gantt_timeline_and_journey_tag_every_element() {
    let svg = svg_of(GANTT);
    let ids = ids_of(GANTT);
    assert_eq!(ids.item_ids(ItemGroup::GanttTask), ["d1", "Code", "r1"]);
    assert_eq!(wrapper_ids(&svg, "node"), ["d1", "Code", "r1"]);
    assert_eq!(wrapper_ids(&svg, "cluster"), ["Build", "Ship"]);
    assert_eq!(wrapper_ids(&svg, "cluster"), ids.cluster_ids());
    assert_eq!(wrapper_ids(&svg, "label"), ["title"]);

    // Timeline: each period, then its events.
    let svg = svg_of(TIMELINE);
    let ids = ids_of(TIMELINE);
    assert_eq!(
        wrapper_ids(&svg, "node"),
        ["2002", "LinkedIn", "Facebook", "2004", "Facebook#1"]
    );
    assert_eq!(wrapper_ids(&svg, "cluster"), ids.cluster_ids());
    assert_eq!(wrapper_ids(&svg, "cluster"), ["Early", "Late"]);
    assert_eq!(wrapper_ids(&svg, "label"), ["title"]);

    let svg = svg_of(JOURNEY);
    let ids = ids_of(JOURNEY);
    assert_eq!(wrapper_ids(&svg, "node"), ["Wake", "Work", "Sleep"]);
    assert_eq!(wrapper_ids(&svg, "cluster"), ids.cluster_ids());
    assert_eq!(wrapper_ids(&svg, "cluster"), ["Morning", "Night"]);
    assert_eq!(
        wrapper_ids(&svg, "label"),
        ["title", "Me/legend", "Cat/legend"]
    );
}

#[test]
fn gantt_timeline_and_journey_follow_the_css_table() {
    for (name, source) in [
        ("gantt", GANTT),
        ("timeline", TIMELINE),
        ("journey", JOURNEY),
    ] {
        assert_follows_css_table(name, &svg_of(source));
    }
}

#[test]
fn journey_actor_classes_are_numbered_like_mermaid() {
    let svg = svg_of(JOURNEY);
    // Legend circle, then one dot per task the actor takes part in.
    let count = |class: &str| {
        tags(&svg, "circle")
            .iter()
            .filter(|a| a.get("class").map(String::as_str) == Some(class))
            .count()
    };
    assert_eq!(count("actor-0"), 4);
    assert_eq!(count("actor-1"), 2);
    assert!(has_class(&svg, "text", "legend"));
}

const GITGRAPH: &str = "gitGraph\ncommit id: \"a\"\nbranch dev\ncommit id: \"b\"\ncheckout main\ncommit id: \"c\"\nmerge dev id: \"m\"";

#[test]
fn gitgraph_tags_commits_links_and_branches() {
    let svg = svg_of(GITGRAPH);
    let ids = ids_of(GITGRAPH);
    // A commit's bullet, then (after every bullet) its label.
    assert_eq!(
        wrapper_ids(&svg, "node"),
        ["a", "b", "c", "m", "a", "b", "c", "m"]
    );
    assert_eq!(wrapper_ids(&svg, "cluster"), ["main", "dev"]);
    let edges = wrappers(&svg, "edge");
    assert_eq!(
        edges.iter().map(|(id, _)| id.clone()).collect::<Vec<_>>(),
        ids.edge_ids()
    );
    assert_eq!(wrapper_ids(&svg, "edge")[..2], ["a->b", "a->c"]);
    for (id, attrs) in &edges {
        let (from, to) = id.split_once("->").unwrap();
        assert_eq!(attrs["data-mmdr-source"], from);
        assert_eq!(attrs["data-mmdr-target"], to);
        assert_eq!(ids.edge(attrs["data-index"].parse().unwrap()), id);
    }
    assert_follows_css_table("gitgraph", &svg);
}

const C4: &str = "C4Context\nPerson(admin, \"Admin\")\nSystem(sys, \"Inventory\")\nRel(admin, sys, \"Manages\")\nBoundary(b0, \"Services\") {\nContainer(api, \"API\")\nContainer(worker, \"Worker\")\nRel(api, worker, \"Queues\")\n}";
const ARCHITECTURE: &str = "architecture-beta\ngroup api(cloud)[API]\nservice web(server)[Web] in api\nservice db(database)[DB] in api\nweb:R --> L:db";
const REQUIREMENT: &str = "requirementDiagram\nrequirement req1 {\nid: 1\ntext: User logs in\n}\nelement el1 {\ntype: system\n}\nel1 - satisfies -> req1";

/// Every edge wrapper is named by `ElementIds` at its `data-index`, and its
/// source and target are the two halves of that name.
fn assert_edges_match_ids(svg: &str, ids: &ElementIds) {
    let edges = wrappers(svg, "edge");
    assert!(!edges.is_empty());
    for (id, attrs) in &edges {
        assert_eq!(ids.edge(attrs["data-index"].parse().unwrap()), id);
        let pair = format!(
            "{}->{}",
            attrs["data-mmdr-source"], attrs["data-mmdr-target"]
        );
        assert!(id.starts_with(&pair), "{id} vs {pair}");
    }
}

#[test]
fn c4_architecture_and_requirement_tag_every_element() {
    let svg = svg_of(C4);
    let ids = ids_of(C4);
    let mut nodes = wrapper_ids(&svg, "node");
    nodes.sort();
    assert_eq!(nodes, ["admin", "api", "sys", "worker"]);
    assert_eq!(wrapper_ids(&svg, "cluster"), ["b0"]);
    assert_eq!(wrapper_ids(&svg, "edge"), ["admin->sys", "api->worker"]);
    assert_edges_match_ids(&svg, &ids);
    assert!(has_class(&svg, "g", "person-man"));

    let svg = svg_of(ARCHITECTURE);
    let ids = ids_of(ARCHITECTURE);
    let mut nodes = wrapper_ids(&svg, "node");
    nodes.sort();
    assert_eq!(nodes, ["db", "web"]);
    let clusters = wrappers(&svg, "cluster");
    assert_eq!(clusters.len(), 1);
    assert_eq!(clusters[0].0, ids.cluster_ids()[0]);
    let web = wrappers(&svg, "node")
        .into_iter()
        .find(|(id, _)| id == "web")
        .unwrap();
    assert_eq!(web.1["data-mmdr-parent"], clusters[0].0);
    assert_eq!(wrapper_ids(&svg, "edge"), ["web->db"]);
    assert_edges_match_ids(&svg, &ids);
    assert_follows_css_table("architecture", &svg);

    let svg = svg_of(REQUIREMENT);
    let ids = ids_of(REQUIREMENT);
    let mut nodes = wrapper_ids(&svg, "node");
    nodes.sort();
    assert_eq!(nodes, ["el1", "req1"]);
    assert_eq!(wrapper_ids(&svg, "edge"), ["el1->req1"]);
    assert_edges_match_ids(&svg, &ids);
    assert_eq!(tags(&svg, "svg")[0]["class"], "requirementDiagram");
    assert_follows_css_table("requirement", &svg);
}

#[test]
fn the_error_page_is_one_decoration() {
    let (theme, mut config) = (
        crate::theme::Theme::modern(),
        crate::config::LayoutConfig::default(),
    );
    config.treemap.render_mode = crate::config::TreemapRenderMode::Error;
    let layout = crate::layout::compute_layout(
        &graph_of("treemap-beta\n\"A\"\n    \"B\": 1"),
        &theme,
        &config,
    );
    let svg = crate::render::render_svg(&layout, &theme, &config);
    assert_eq!(wrapper_ids(&svg, "decoration"), ["error"]);
    assert!(wrapper_ids(&svg, "node").is_empty());
    assert_eq!(tags(&svg, "svg")[0].get("class"), None);
}

/// The text of the first `<tspan>` or `<text>` inside the wrapper of
/// cluster `id`.
fn cluster_text(svg: &str, id: &str) -> String {
    let start = svg
        .find(&format!("data-mmdr-id=\"{id}\" data-mmdr-kind=\"cluster\""))
        .unwrap_or_else(|| panic!("no cluster {id}"));
    let rest = &svg[start..];
    let rest = &rest[..rest.find("</g>").unwrap()];
    let text = &rest[rest.find("<text").expect("cluster text")..];
    let inner = text
        .split('>')
        .find(|part| !part.starts_with('<') && !part.trim().is_empty());
    inner.unwrap().split('<').next().unwrap().to_string()
}

#[test]
fn a_section_keeps_its_id_when_an_earlier_section_is_empty() {
    let gantt = "gantt\ndateFormat YYYY-MM-DD\nsection A\nOne :a1, 2024-01-01, 2d\nsection Empty\nsection C\nTwo :c1, 2024-01-03, 2d";
    let svg = svg_of(gantt);
    assert_eq!(wrapper_ids(&svg, "cluster"), ["A", "C"]);
    assert_eq!(cluster_text(&svg, "A"), "A");
    assert_eq!(cluster_text(&svg, "C"), "C");

    let journey = "journey\nsection S1\nWake: 3: Me\nsection Empty\nsection S3\nSleep: 4: Me";
    let svg = svg_of(journey);
    assert_eq!(wrapper_ids(&svg, "cluster"), ["S1", "S3"]);
    assert_eq!(cluster_text(&svg, "S1"), "S1");
    assert_eq!(cluster_text(&svg, "S3"), "S3");
}
