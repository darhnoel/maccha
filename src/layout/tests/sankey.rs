//! Sankey nodes keep a gap in their column, stay on the canvas, and links
//! attach inside their nodes in an order that does not cross needlessly.

use super::*;

fn sankey(source: &str) -> SankeyLayout {
    let graph = parse_mermaid(source).unwrap().graph;
    let layout = compute_layout(
        &graph,
        &crate::theme::Theme::modern(),
        &LayoutConfig::default(),
    );
    let DiagramData::Sankey(sankey) = layout.diagram else {
        panic!("not a Sankey layout");
    };
    sankey
}

fn fixture(path: &str) -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

const FIXTURES: [&str; 5] = [
    "tests/i18n/fixtures/km/sankey.mmd",
    "benches/fixtures/expanded/sankey_energy.mmd",
    "benches/fixtures/sankey_medium.mmd",
    "docs/comparison_sources/sankey_basic.mmd",
    "tests/fixtures/sankey/basic.mmd",
];

#[test]
fn nodes_in_a_column_keep_a_gap() {
    // Audit row 19: the nodes of a column were packed edge to edge and
    // filled the whole height.
    for path in FIXTURES {
        let s = sankey(&fixture(path));
        let max_rank = s.nodes.iter().map(|n| n.rank).max().unwrap();
        for rank in 0..=max_rank {
            let mut column: Vec<_> = s.nodes.iter().filter(|n| n.rank == rank).collect();
            column.sort_by(|a, b| a.y.total_cmp(&b.y));
            for pair in column.windows(2) {
                let gap = pair[1].y - (pair[0].y + pair[0].height);
                assert!(
                    gap >= 10.0,
                    "{path}: {} and {} only {gap} apart",
                    pair[0].id,
                    pair[1].id
                );
            }
        }
    }
}

#[test]
fn nodes_and_links_stay_on_the_canvas() {
    for path in FIXTURES {
        let s = sankey(&fixture(path));
        for n in &s.nodes {
            assert!(
                n.y >= -0.01 && n.y + n.height <= s.height + 0.01,
                "{path}: node {} at {}..{}",
                n.id,
                n.y,
                n.y + n.height
            );
        }
        for l in &s.links {
            for y in [l.start.1, l.end.1] {
                assert!(
                    y - l.thickness / 2.0 >= -0.01 && y + l.thickness / 2.0 <= s.height + 0.01,
                    "{path}: link {}->{}",
                    l.source,
                    l.target
                );
            }
        }
    }
}

#[test]
fn links_attach_inside_their_nodes() {
    for path in FIXTURES {
        let s = sankey(&fixture(path));
        let node = |id: &str| s.nodes.iter().find(|n| n.id == id).unwrap();
        for l in &s.links {
            for (n, y) in [(node(&l.source), l.start.1), (node(&l.target), l.end.1)] {
                let (top, bottom) = (y - l.thickness / 2.0, y + l.thickness / 2.0);
                assert!(
                    top >= n.y - 0.01 && bottom <= n.y + n.height + 0.01,
                    "{path}: {}->{} at {top}..{bottom} outside {} {}..{}",
                    l.source,
                    l.target,
                    n.id,
                    n.y,
                    n.y + n.height
                );
            }
        }
    }
}

#[test]
fn links_leave_a_node_in_the_order_of_their_targets() {
    for path in FIXTURES {
        let s = sankey(&fixture(path));
        let node = |id: &str| s.nodes.iter().find(|n| n.id == id).unwrap();
        for n in &s.nodes {
            let mut out: Vec<_> = s
                .links
                .iter()
                .filter(|l| l.source == n.id && node(&l.target).rank > n.rank)
                .collect();
            out.sort_by(|a, b| a.start.1.total_cmp(&b.start.1));
            for pair in out.windows(2) {
                assert!(
                    node(&pair[0].target).y <= node(&pair[1].target).y,
                    "{path}: links from {} cross",
                    n.id
                );
            }
        }
    }
}
