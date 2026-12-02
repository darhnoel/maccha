//! Node and link positions in a Sankey diagram, after d3-sankey (the layout
//! mermaid.js uses): columns scaled to fit with a gap between nodes, nodes
//! relaxed toward the nodes they link to, links ordered by the node at
//! their other end.

use super::SankeyGraph;

/// Sweeps of relaxation (d3-sankey's default).
const ITERATIONS: usize = 6;

/// Where everything goes, by node and edge index.
pub(super) struct SankeyPositions {
    pub(super) node_y: Vec<f32>,
    pub(super) node_h: Vec<f32>,
    /// Each link's thickness, and the centre of its band where it leaves
    /// its source and enters its target.
    pub(super) link_width: Vec<f32>,
    pub(super) link_start_y: Vec<f32>,
    pub(super) link_end_y: Vec<f32>,
}

/// Places the nodes of `columns` (node indexes, top to bottom) in a canvas
/// `height` tall, at most `padding` apart.
pub(super) fn position_sankey(
    sg: &SankeyGraph,
    ranks: &[usize],
    totals: &[f32],
    columns: &[Vec<usize>],
    height: f32,
    padding: f32,
) -> SankeyPositions {
    let tallest = columns.iter().map(Vec::len).max().unwrap_or(1);
    let py = if tallest > 1 {
        padding.min(height / (tallest - 1) as f32)
    } else {
        padding
    };
    let ky = columns
        .iter()
        .filter_map(|column| {
            let sum: f32 = column.iter().map(|&n| totals[n]).sum();
            (sum > 0.0).then(|| (height - (column.len().saturating_sub(1)) as f32 * py) / sum)
        })
        .fold(f32::INFINITY, f32::min);
    let ky = if ky.is_finite() { ky.max(0.0) } else { 1.0 };

    let mut state = State {
        sg,
        ranks,
        py,
        height,
        y0: vec![0.0; sg.node_count],
        y1: vec![0.0; sg.node_count],
        width: sg.edges_data.iter().map(|e| e.value * ky).collect(),
        out_links: sg.outgoing.clone(),
        in_links: sg.incoming.clone(),
    };
    let mut columns = columns.to_vec();
    for column in &columns {
        state.initialize(column, totals, ky);
    }
    for i in 0..ITERATIONS {
        let alpha = 0.99f32.powi(i as i32);
        let beta = (1.0 - alpha).max((i + 1) as f32 / ITERATIONS as f32);
        for c in (0..columns.len().saturating_sub(1)).rev() {
            state.relax_toward_targets(&columns[c], alpha);
            state.settle(&mut columns[c], beta);
        }
        for c in 1..columns.len() {
            state.relax_toward_sources(&columns[c], alpha);
            state.settle(&mut columns[c], beta);
        }
    }
    state.positions()
}

struct State<'a> {
    sg: &'a SankeyGraph,
    ranks: &'a [usize],
    py: f32,
    height: f32,
    y0: Vec<f32>,
    y1: Vec<f32>,
    width: Vec<f32>,
    /// Each node's outgoing and incoming edges, kept ordered by the
    /// position of the node at their other end.
    out_links: Vec<Vec<usize>>,
    in_links: Vec<Vec<usize>>,
}

impl State<'_> {
    fn source(&self, edge: usize) -> usize {
        self.sg.edges_data[edge].from_idx
    }

    fn target(&self, edge: usize) -> usize {
        self.sg.edges_data[edge].to_idx
    }

    /// How many columns `edge` runs forward; 0 for a link back or within a
    /// column, which relaxation ignores.
    fn span(&self, edge: usize) -> f32 {
        let (s, t) = (self.ranks[self.source(edge)], self.ranks[self.target(edge)]);
        t.saturating_sub(s) as f32
    }

    /// Stacks a column from the top with the gap, then spreads the room left
    /// over evenly around its nodes.
    fn initialize(&mut self, column: &[usize], totals: &[f32], ky: f32) {
        let mut y = 0.0;
        for &n in column {
            self.y0[n] = y;
            self.y1[n] = y + totals[n] * ky;
            y = self.y1[n] + self.py;
        }
        let spare = (self.height - y + self.py) / (column.len() + 1) as f32;
        for (i, &n) in column.iter().enumerate() {
            let dy = spare * (i + 1) as f32;
            self.y0[n] += dy;
            self.y1[n] += dy;
        }
        for &n in column {
            self.reorder_own_links(n);
        }
    }

    /// Moves each node of a column toward the weighted middle of where its
    /// incoming links would want it.
    fn relax_toward_sources(&mut self, column: &[usize], alpha: f32) {
        for &target in column {
            let (mut y, mut w) = (0.0, 0.0);
            for &edge in &self.in_links[target] {
                let v = self.sg.edges_data[edge].value * self.span(edge);
                y += self.target_top(self.source(edge), target) * v;
                w += v;
            }
            if w > 0.0 {
                self.shift(target, (y / w - self.y0[target]) * alpha);
                self.reorder_neighbour_links(target);
            }
        }
    }

    /// The same toward the nodes its outgoing links reach.
    fn relax_toward_targets(&mut self, column: &[usize], alpha: f32) {
        for &source in column {
            let (mut y, mut w) = (0.0, 0.0);
            for &edge in &self.out_links[source] {
                let v = self.sg.edges_data[edge].value * self.span(edge);
                y += self.source_top(source, self.target(edge)) * v;
                w += v;
            }
            if w > 0.0 {
                self.shift(source, (y / w - self.y0[source]) * alpha);
                self.reorder_neighbour_links(source);
            }
        }
    }

    fn shift(&mut self, node: usize, dy: f32) {
        self.y0[node] += dy;
        self.y1[node] += dy;
    }

    /// Where `target`'s top would be for its link from `source` to run level.
    fn target_top(&self, source: usize, target: usize) -> f32 {
        let out = &self.out_links[source];
        let mut y = self.y0[source] - (out.len() as f32 - 1.0) * self.py / 2.0;
        for &edge in out {
            if self.target(edge) == target {
                break;
            }
            y += self.width[edge] + self.py;
        }
        for &edge in &self.in_links[target] {
            if self.source(edge) == source {
                break;
            }
            y -= self.width[edge];
        }
        y
    }

    /// Where `source`'s top would be for its link to `target` to run level.
    fn source_top(&self, source: usize, target: usize) -> f32 {
        let inc = &self.in_links[target];
        let mut y = self.y0[target] - (inc.len() as f32 - 1.0) * self.py / 2.0;
        for &edge in inc {
            if self.source(edge) == source {
                break;
            }
            y += self.width[edge] + self.py;
        }
        for &edge in &self.out_links[source] {
            if self.target(edge) == target {
                break;
            }
            y -= self.width[edge];
        }
        y
    }

    /// Sorts a column top to bottom and pushes overlapping nodes apart,
    /// keeping them on the canvas.
    fn settle(&mut self, column: &mut [usize], beta: f32) {
        column.sort_by(|&a, &b| self.y0[a].total_cmp(&self.y0[b]).then(a.cmp(&b)));
        let Some(&middle) = column.get(column.len() / 2) else {
            return;
        };
        let i = column.len() / 2;
        self.push_up(column, self.y0[middle] - self.py, i as isize - 1, beta);
        self.push_down(column, self.y1[middle] + self.py, i + 1, beta);
        self.push_up(column, self.height, column.len() as isize - 1, beta);
        self.push_down(column, 0.0, 0, beta);
    }

    fn push_down(&mut self, column: &[usize], mut y: f32, from: usize, alpha: f32) {
        for &n in &column[from.min(column.len())..] {
            let dy = (y - self.y0[n]) * alpha;
            if dy > 1e-6 {
                self.shift(n, dy);
            }
            y = self.y1[n] + self.py;
        }
    }

    fn push_up(&mut self, column: &[usize], mut y: f32, from: isize, alpha: f32) {
        let mut i = from;
        while i >= 0 {
            let n = column[i as usize];
            let dy = (self.y1[n] - y) * alpha;
            if dy > 1e-6 {
                self.shift(n, -dy);
            }
            y = self.y0[n] - self.py;
            i -= 1;
        }
    }

    /// Orders `node`'s own links by the node at their other end.
    fn reorder_own_links(&mut self, node: usize) {
        let mut out = std::mem::take(&mut self.out_links[node]);
        out.sort_by(|&a, &b| self.by_node(self.target(a), self.target(b), a, b));
        self.out_links[node] = out;
        let mut inc = std::mem::take(&mut self.in_links[node]);
        inc.sort_by(|&a, &b| self.by_node(self.source(a), self.source(b), a, b));
        self.in_links[node] = inc;
    }

    /// After `node` moved: reorders the links of the nodes it links to.
    fn reorder_neighbour_links(&mut self, node: usize) {
        let sources: Vec<usize> = self.in_links[node]
            .iter()
            .map(|&e| self.source(e))
            .collect();
        let targets: Vec<usize> = self.out_links[node]
            .iter()
            .map(|&e| self.target(e))
            .collect();
        for n in sources.into_iter().chain(targets) {
            self.reorder_own_links(n);
        }
    }

    fn by_node(&self, a: usize, b: usize, edge_a: usize, edge_b: usize) -> std::cmp::Ordering {
        self.y0[a].total_cmp(&self.y0[b]).then(edge_a.cmp(&edge_b))
    }

    /// The final node boxes and link bands, each node's links stacked from
    /// its top in order.
    fn positions(mut self) -> SankeyPositions {
        for n in 0..self.sg.node_count {
            self.reorder_own_links(n);
        }
        let edges = self.sg.edges_data.len();
        let (mut start, mut end) = (vec![0.0; edges], vec![0.0; edges]);
        for n in 0..self.sg.node_count {
            let mut y = self.y0[n];
            for &e in &self.out_links[n] {
                start[e] = y + self.width[e] / 2.0;
                y += self.width[e];
            }
            let mut y = self.y0[n];
            for &e in &self.in_links[n] {
                end[e] = y + self.width[e] / 2.0;
                y += self.width[e];
            }
        }
        SankeyPositions {
            node_h: self.y0.iter().zip(&self.y1).map(|(a, b)| b - a).collect(),
            node_y: self.y0,
            link_width: self.width,
            link_start_y: start,
            link_end_y: end,
        }
    }
}
