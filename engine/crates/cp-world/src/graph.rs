//! The road network as a graph.
//!
//! Neighbours are sorted by node id, and the heap orders by (time, node id),
//! so shortest paths, including tie-breaks between equal-cost routes, are
//! identical on every run.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use cp_core::TravelTime;

use crate::model::{NodeId, RoadId, World};

/// Adjacency lists over a world's roads.
#[derive(Debug, Clone)]
pub struct RoadGraph {
    /// For each node: (neighbour, road, free-flow time), sorted by neighbour id.
    adjacency: Vec<Vec<(NodeId, RoadId, TravelTime)>>,
}

/// The result of a single-source search.
#[derive(Debug, Clone)]
pub struct ShortestPaths {
    pub source: NodeId,
    /// Free-flow time from the source; `UNREACHABLE` if there is no route.
    pub time: Vec<TravelTime>,
    /// The previous node on the best route, `None` for the source and unreachable nodes.
    pub prev: Vec<Option<NodeId>>,
}

impl RoadGraph {
    pub fn new(world: &World) -> Self {
        let mut adjacency = vec![Vec::new(); world.nodes.len()];
        for road in &world.roads {
            let t = road.free_flow_time();
            adjacency[road.a.index()].push((road.b, road.id, t));
            adjacency[road.b.index()].push((road.a, road.id, t));
        }
        for list in &mut adjacency {
            list.sort_unstable_by_key(|&(n, r, _)| (n, r));
        }
        Self { adjacency }
    }

    pub fn node_count(&self) -> usize {
        self.adjacency.len()
    }

    pub fn neighbours(&self, node: NodeId) -> &[(NodeId, RoadId, TravelTime)] {
        &self.adjacency[node.index()]
    }

    /// The road joining two adjacent nodes, if any.
    pub fn road_between(&self, a: NodeId, b: NodeId) -> Option<RoadId> {
        self.neighbours(a)
            .iter()
            .find(|&&(n, _, _)| n == b)
            .map(|&(_, r, _)| r)
    }

    /// Dijkstra from `source` by free-flow time.
    pub fn shortest_paths(&self, source: NodeId) -> ShortestPaths {
        let n = self.node_count();
        let mut time = vec![TravelTime::UNREACHABLE; n];
        let mut prev = vec![None; n];
        let mut heap = BinaryHeap::new();
        time[source.index()] = TravelTime::ZERO;
        heap.push(Reverse((TravelTime::ZERO, source)));
        while let Some(Reverse((t, node))) = heap.pop() {
            if t > time[node.index()] {
                continue;
            }
            for &(next, _, edge) in self.neighbours(node) {
                let candidate = t.saturating_add(edge);
                if candidate < time[next.index()] {
                    time[next.index()] = candidate;
                    prev[next.index()] = Some(node);
                    heap.push(Reverse((candidate, next)));
                }
            }
        }
        ShortestPaths { source, time, prev }
    }

    /// The fastest route from `from` to `to` as a node list, or `None` if unreachable.
    pub fn route(&self, from: NodeId, to: NodeId) -> Option<Vec<NodeId>> {
        self.shortest_paths(from).path_to(to)
    }

    /// True if every node can reach every other node.
    pub fn is_connected(&self) -> bool {
        self.node_count() == 0
            || self
                .shortest_paths(NodeId(0))
                .time
                .iter()
                .all(|t| t.is_reachable())
    }
}

impl ShortestPaths {
    /// The node list from the source to `to`, or `None` if unreachable.
    pub fn path_to(&self, to: NodeId) -> Option<Vec<NodeId>> {
        if !self.time[to.index()].is_reachable() {
            return None;
        }
        let mut path = vec![to];
        let mut at = to;
        while let Some(p) = self.prev[at.index()] {
            path.push(p);
            at = p;
        }
        path.reverse();
        debug_assert_eq!(path[0], self.source);
        Some(path)
    }
}
