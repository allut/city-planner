//! The three travel networks built from a world: walking, driving and transit.
//!
//! All times are whole deciseconds, so searches over these networks are exact
//! and identical however they are recomputed (docs/PLAN.md S1).

use cp_world::{LineId, RoadGraph, TransitMode, World};

use crate::graph::{Csr, Edge};

/// Walking speed in km/h.
pub const WALK_KMH: u64 = 5;
/// Extra time per stop served, in deciseconds.
pub const DWELL_DS: u32 = 200;
/// Fixed boarding time on top of the average wait (half the headway), in deciseconds.
pub const BOARDING_DS: u32 = 300;

fn ceil_ds(length_m: u32, speed_kmh: u64) -> u32 {
    // t[ds] = 36 * length[m] / speed[km/h]
    u32::try_from((u64::from(length_m) * 36).div_ceil(speed_kmh)).unwrap_or(u32::MAX - 1)
}

/// What a transit-network edge represents (indexed by the edge's tag).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitEdge {
    Walk,
    /// Boarding `line` at stop position `pos`.
    Board {
        line: LineId,
        pos: u32,
    },
    /// Riding `line` from stop position `pos` to `pos + 1`.
    Ride {
        line: LineId,
        pos: u32,
    },
    /// Leaving `line` at stop position `pos`.
    Alight {
        line: LineId,
        pos: u32,
    },
}

/// Walking plus transit: road nodes, then one node per (line, stop position).
#[derive(Debug, Clone)]
pub struct TransitNetwork {
    pub graph: Csr,
    pub kinds: Vec<TransitEdge>,
    /// `route_node[line][pos]`: the graph node for riding `line` at stop `pos`.
    pub route_node: Vec<Vec<u32>>,
}

#[derive(Debug, Clone)]
pub struct Networks {
    pub walk: Csr,
    /// Driving at free-flow speed. Tags are directed link ids: road `r` is
    /// link `2r` from `a` to `b` and link `2r + 1` from `b` to `a`.
    pub car: Csr,
    pub transit: TransitNetwork,
}

/// Directed link id for road `road`, travelled from its `a` end if `forward`.
pub fn link_id(road: usize, forward: bool) -> u32 {
    u32::try_from(2 * road + usize::from(!forward)).expect("link ids fit in u32")
}

fn node(id: cp_world::NodeId) -> u32 {
    id.0
}

impl Networks {
    pub fn build(world: &World) -> Self {
        let n = world.nodes.len();
        let mut walk_edges = Vec::with_capacity(world.roads.len() * 2);
        let mut car_edges = Vec::with_capacity(world.roads.len() * 2);
        for (r, road) in world.roads.iter().enumerate() {
            let walk = ceil_ds(road.length_m, WALK_KMH);
            let car = road.free_flow_time().deciseconds();
            for (from, to, forward) in [(road.a, road.b, true), (road.b, road.a, false)] {
                walk_edges.push(Edge {
                    from: node(from),
                    to: node(to),
                    weight: walk,
                    tag: 0,
                });
                car_edges.push(Edge {
                    from: node(from),
                    to: node(to),
                    weight: car,
                    tag: link_id(r, forward),
                });
            }
        }
        let transit = build_transit(world, &walk_edges);
        Self {
            walk: Csr::new(n, walk_edges),
            car: Csr::new(n, car_edges),
            transit,
        }
    }
}

fn build_transit(world: &World, walk_edges: &[Edge]) -> TransitNetwork {
    let roads = RoadGraph::new(world);
    let mut kinds = vec![TransitEdge::Walk];
    let mut edges: Vec<Edge> = walk_edges.to_vec();
    let mut next_node = u32::try_from(world.nodes.len()).expect("fits");
    let mut route_node = Vec::with_capacity(world.lines.len());

    for line in &world.lines {
        let nodes: Vec<u32> = (0..line.stops.len())
            .map(|_| {
                next_node += 1;
                next_node - 1
            })
            .collect();
        let (factor_num, factor_den) = match line.mode {
            TransitMode::Tram => (11, 10),
            TransitMode::Bus => (5, 4),
        };
        let wait = line.headway_s * 10 / 2 + BOARDING_DS;

        // In-vehicle time between consecutive stops: road time along the path,
        // scaled for the vehicle, plus a dwell at the next stop.
        let mut path_at = 0usize;
        let mut segment_times = Vec::with_capacity(line.stops.len().saturating_sub(1));
        for pair in line.stops.windows(2) {
            let target = world.stops[pair[1].index()].node;
            let mut road_ds = 0u64;
            while line.path[path_at] != target {
                let (a, b) = (line.path[path_at], line.path[path_at + 1]);
                let road = roads.road_between(a, b).expect("line paths follow roads");
                road_ds += u64::from(world.roads[road.index()].free_flow_time().deciseconds());
                path_at += 1;
            }
            let ride = (road_ds * factor_num).div_ceil(factor_den);
            segment_times.push(u32::try_from(ride).unwrap_or(u32::MAX - 1) + DWELL_DS);
        }

        let last = line.stops.len() - 1;
        for (pos, &stop) in line.stops.iter().enumerate() {
            let road_node = node(world.stops[stop.index()].node);
            let here = nodes[pos];
            let p = u32::try_from(pos).expect("fits");
            if pos < last {
                kinds.push(TransitEdge::Board {
                    line: line.id,
                    pos: p,
                });
                edges.push(Edge {
                    from: road_node,
                    to: here,
                    weight: wait,
                    tag: u32::try_from(kinds.len() - 1).expect("fits"),
                });
                kinds.push(TransitEdge::Ride {
                    line: line.id,
                    pos: p,
                });
                edges.push(Edge {
                    from: here,
                    to: nodes[pos + 1],
                    weight: segment_times[pos],
                    tag: u32::try_from(kinds.len() - 1).expect("fits"),
                });
            }
            if pos > 0 {
                kinds.push(TransitEdge::Alight {
                    line: line.id,
                    pos: p,
                });
                edges.push(Edge {
                    from: here,
                    to: road_node,
                    weight: 0,
                    tag: u32::try_from(kinds.len() - 1).expect("fits"),
                });
            }
        }
        route_node.push(nodes);
    }

    TransitNetwork {
        graph: Csr::new(next_node as usize, edges),
        kinds,
        route_node,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn walking_time_rounds_up() {
        // 100 m at 5 km/h = 72 s = 720 ds.
        assert_eq!(ceil_ds(100, WALK_KMH), 720);
        assert_eq!(ceil_ds(101, WALK_KMH), 728);
    }

    #[test]
    fn link_ids_pair_up_per_road() {
        assert_eq!(link_id(0, true), 0);
        assert_eq!(link_id(0, false), 1);
        assert_eq!(link_id(7, false), 15);
    }
}
