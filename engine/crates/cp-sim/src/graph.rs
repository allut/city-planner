//! A compact directed graph and the integer shortest-path search over it.
//!
//! Edges are sorted by (from, to, tag) when the graph is built, and the heap
//! orders by (time, node), so every search, including its tie-breaks, is the
//! same on every run.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Unreachable, in deciseconds.
pub const UNREACHABLE: u32 = u32::MAX;

/// No predecessor edge.
pub const NO_EDGE: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edge {
    pub from: u32,
    pub to: u32,
    /// Traversal time in deciseconds.
    pub weight: u32,
    /// Caller-defined meaning: a road link id, a transit edge kind index...
    pub tag: u32,
}

/// Compressed sparse rows: the out-edges of node `v` are `offsets[v]..offsets[v + 1]`.
#[derive(Debug, Clone)]
pub struct Csr {
    offsets: Vec<u32>,
    edges: Vec<Edge>,
}

fn to_u32(v: usize) -> u32 {
    u32::try_from(v).expect("graph sizes fit in u32")
}

impl Csr {
    pub fn new(node_count: usize, mut edges: Vec<Edge>) -> Self {
        edges.sort_unstable();
        let mut offsets = vec![0u32; node_count + 1];
        for e in &edges {
            offsets[e.from as usize + 1] += 1;
        }
        for v in 0..node_count {
            offsets[v + 1] += offsets[v];
        }
        Self { offsets, edges }
    }

    pub fn node_count(&self) -> usize {
        self.offsets.len() - 1
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn out_edges(&self, v: u32) -> &[Edge] {
        let v = v as usize;
        &self.edges[self.offsets[v] as usize..self.offsets[v + 1] as usize]
    }

    /// Index of an edge in the sorted edge list, as returned in `pred`.
    pub fn edge(&self, index: u32) -> &Edge {
        &self.edges[index as usize]
    }

    /// The same graph with every edge reversed (tags kept).
    pub fn reversed(&self) -> Self {
        let edges = self
            .edges
            .iter()
            .map(|e| Edge {
                from: e.to,
                to: e.from,
                ..*e
            })
            .collect();
        Self::new(self.node_count(), edges)
    }
}

/// The result of a search: times, predecessor edges, and settlement order.
#[derive(Debug, Clone)]
pub struct Search {
    pub time: Vec<u32>,
    /// Index of the edge each node was reached by, or `NO_EDGE`.
    pub pred: Vec<u32>,
    /// Nodes in the order they were settled (non-decreasing time).
    pub order: Vec<u32>,
}

/// Reusable buffers for repeated searches over one graph.
#[derive(Debug)]
pub struct Searcher {
    search: Search,
    heap: BinaryHeap<Reverse<(u32, u32)>>,
}

impl Searcher {
    pub fn new(node_count: usize) -> Self {
        Self {
            search: Search {
                time: vec![UNREACHABLE; node_count],
                pred: vec![NO_EDGE; node_count],
                order: Vec::with_capacity(node_count),
            },
            heap: BinaryHeap::new(),
        }
    }

    /// Dijkstra from every source at once (time 0 at each).
    pub fn run(&mut self, graph: &Csr, sources: &[u32]) -> &Search {
        let s = &mut self.search;
        s.time.fill(UNREACHABLE);
        s.pred.fill(NO_EDGE);
        s.order.clear();
        self.heap.clear();
        for &src in sources {
            if s.time[src as usize] != 0 {
                s.time[src as usize] = 0;
                self.heap.push(Reverse((0, src)));
            }
        }
        while let Some(Reverse((t, v))) = self.heap.pop() {
            if t > s.time[v as usize] {
                continue;
            }
            s.order.push(v);
            let first = graph.offsets[v as usize];
            for (i, e) in graph.out_edges(v).iter().enumerate() {
                let candidate = t.saturating_add(e.weight);
                if candidate < s.time[e.to as usize] {
                    s.time[e.to as usize] = candidate;
                    s.pred[e.to as usize] = first + to_u32(i);
                    self.heap.push(Reverse((candidate, e.to)));
                }
            }
        }
        &self.search
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(from: u32, to: u32, weight: u32) -> Edge {
        Edge {
            from,
            to,
            weight,
            tag: 0,
        }
    }

    #[test]
    fn shortest_times_and_settlement_order() {
        // 0 -> 1 -> 2 costs 3; 0 -> 2 direct costs 5.
        let g = Csr::new(4, vec![e(0, 1, 1), e(1, 2, 2), e(0, 2, 5)]);
        let mut searcher = Searcher::new(4);
        let s = searcher.run(&g, &[0]);
        assert_eq!(s.time, vec![0, 1, 3, UNREACHABLE]);
        assert_eq!(s.order, vec![0, 1, 2]);
        assert_eq!(g.edge(s.pred[2]).from, 1);
    }

    #[test]
    fn multi_source_takes_the_nearest() {
        let g = Csr::new(3, vec![e(0, 1, 10), e(2, 1, 4)]);
        let mut searcher = Searcher::new(3);
        assert_eq!(searcher.run(&g, &[0, 2]).time[1], 4);
    }

    #[test]
    fn reversal_swaps_direction() {
        let g = Csr::new(2, vec![e(0, 1, 7)]).reversed();
        let mut searcher = Searcher::new(2);
        assert_eq!(searcher.run(&g, &[1]).time[0], 7);
        assert_eq!(searcher.run(&g, &[0]).time[1], UNREACHABLE);
    }
}
