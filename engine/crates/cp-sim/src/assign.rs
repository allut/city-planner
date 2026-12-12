//! Static user-equilibrium traffic assignment (Frank-Wolfe).
//!
//! Link travel time follows the BPR curve `t = t0 * (1 + 0.15 * (v/c)^4)`.
//! Each iteration loads all demand onto the current shortest paths
//! ("all-or-nothing"), then moves part of the way towards that loading, by the
//! step that minimises the Beckmann objective. It stops when the relative gap
//! (how much shorter the shortest paths are than the paths in use) falls
//! below the threshold.
//!
//! The iteration is approximate, which is why continuous outputs get a 1%
//! tolerance in docs/PLAN.md S1. Everything runs serially in a fixed order with
//! plain arithmetic, so it is still bit-identical from run to run.

use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

use cp_world::World;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::demand::Demand;
use crate::graph::{Csr, NO_EDGE};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AssignmentParams {
    /// Stop once the relative gap is below this.
    pub target_gap: f64,
    pub max_iterations: u32,
}

impl Default for AssignmentParams {
    fn default() -> Self {
        Self {
            target_gap: 1e-4,
            max_iterations: 300,
        }
    }
}

/// Per directed link (see `networks::link_id`).
#[derive(Debug, Clone)]
pub struct LinkSet {
    /// Free-flow time, seconds.
    pub t0: Vec<f64>,
    /// Vehicles per hour at capacity.
    pub capacity: Vec<f64>,
    pub length_m: Vec<f64>,
}

impl LinkSet {
    pub fn new(world: &World) -> Self {
        let n = world.roads.len() * 2;
        let mut set = Self {
            t0: Vec::with_capacity(n),
            capacity: Vec::with_capacity(n),
            length_m: Vec::with_capacity(n),
        };
        for road in &world.roads {
            for _ in 0..2 {
                set.t0
                    .push(f64::from(road.free_flow_time().deciseconds()) / 10.0);
                set.capacity.push(f64::from(road.capacity_vph));
                set.length_m.push(f64::from(road.length_m));
            }
        }
        set
    }

    pub fn len(&self) -> usize {
        self.t0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.t0.is_empty()
    }

    /// BPR travel time in seconds for link `l` carrying `v` vehicles per hour.
    pub fn time(&self, l: usize, v: f64) -> f64 {
        let r = v / self.capacity[l];
        let r2 = r * r;
        self.t0[l] * (1.0 + 0.15 * r2 * r2)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct AssignmentSummary {
    pub iterations: u32,
    /// Relative gap at the end: 0 is a perfect equilibrium.
    pub relative_gap: f64,
    pub converged: bool,
    /// Total time spent driving in the peak hour, in vehicle-hours.
    pub vehicle_hours: f64,
    pub vehicle_km: f64,
    /// The highest volume-to-capacity ratio on any link.
    pub max_volume_capacity: f64,
}

#[derive(Debug, Clone)]
pub struct Assignment {
    /// Vehicles per hour on each directed link.
    pub flow: Vec<f64>,
    /// Congested travel time on each directed link, seconds.
    pub time: Vec<f64>,
    pub summary: AssignmentSummary,
}

/// A non-negative f64 with a total order, for the heap.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cost(f64);

impl Eq for Cost {}

impl PartialOrd for Cost {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Cost {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.total_cmp(&other.0)
    }
}

/// Shortest-path search with float link costs, reusing its buffers.
struct FloatSearcher {
    cost: Vec<f64>,
    pred: Vec<u32>,
    order: Vec<u32>,
    pending: Vec<f64>,
    heap: BinaryHeap<Reverse<(Cost, u32)>>,
}

impl FloatSearcher {
    fn new(n: usize) -> Self {
        Self {
            cost: vec![f64::INFINITY; n],
            pred: vec![NO_EDGE; n],
            order: Vec::with_capacity(n),
            pending: vec![0.0; n],
            heap: BinaryHeap::new(),
        }
    }

    fn run(&mut self, graph: &Csr, link_cost: &[f64], source: u32) {
        self.cost.fill(f64::INFINITY);
        self.pred.fill(NO_EDGE);
        self.order.clear();
        self.heap.clear();
        self.cost[source as usize] = 0.0;
        self.heap.push(Reverse((Cost(0.0), source)));
        while let Some(Reverse((Cost(c), v))) = self.heap.pop() {
            if c > self.cost[v as usize] {
                continue;
            }
            self.order.push(v);
            for e in graph.out_edges(v) {
                let candidate = c + link_cost[e.tag as usize];
                if candidate < self.cost[e.to as usize] {
                    self.cost[e.to as usize] = candidate;
                    self.pred[e.to as usize] = e.tag;
                    self.heap.push(Reverse((Cost(candidate), e.to)));
                }
            }
        }
    }
}

/// Origin-destination pairs with demand, grouped by origin node.
struct OdRows {
    origins: Vec<u32>,
    /// For each origin: (destination node, vehicles per hour).
    rows: Vec<Vec<(u32, f64)>>,
}

impl OdRows {
    fn new(world: &World, demand: &Demand) -> Self {
        let z = demand.zones;
        let mut origins = Vec::new();
        let mut rows = Vec::new();
        for o in 0..z {
            let row: Vec<(u32, f64)> = (0..z)
                .filter(|&d| demand.car_vph[o * z + d] > 0.0)
                .map(|d| (world.zones[d].access_node.0, demand.car_vph[o * z + d]))
                .collect();
            if !row.is_empty() {
                origins.push(world.zones[o].access_node.0);
                rows.push(row);
            }
        }
        Self { origins, rows }
    }
}

/// Loads all demand onto shortest paths under `link_cost`. Returns the flows
/// and the total shortest-path cost (vehicle-seconds).
fn all_or_nothing(
    graph: &Csr,
    od: &OdRows,
    link_cost: &[f64],
    searcher: &mut FloatSearcher,
    links: usize,
) -> (Vec<f64>, f64) {
    let mut flow = vec![0.0; links];
    let mut shortest_total = 0.0;
    for (&origin, row) in od.origins.iter().zip(&od.rows) {
        searcher.run(graph, link_cost, origin);
        for &(dest, vph) in row {
            searcher.pending[dest as usize] += vph;
            shortest_total += vph * searcher.cost[dest as usize];
        }
        // Push demand back towards the origin, farthest nodes first.
        for &v in searcher.order.iter().rev() {
            let amount = searcher.pending[v as usize];
            if amount == 0.0 {
                continue;
            }
            searcher.pending[v as usize] = 0.0;
            let link = searcher.pred[v as usize];
            if link == NO_EDGE {
                continue; // the origin itself
            }
            flow[link as usize] += amount;
            // The link's tail is its pair's head: link 2r runs a->b, 2r+1 runs b->a.
            let tail = graph_tail(graph, link, v);
            searcher.pending[tail as usize] += amount;
        }
    }
    (flow, shortest_total)
}

/// The node a directed link starts from, given the node it ends at.
fn graph_tail(graph: &Csr, link: u32, head: u32) -> u32 {
    // The reversed edge out of `head` with the paired tag leads back to the tail.
    let pair = link ^ 1;
    graph
        .out_edges(head)
        .iter()
        .find(|e| e.tag == pair)
        .map(|e| e.to)
        .expect("every road is two-way")
}

pub fn assign(world: &World, car: &Csr, demand: &Demand, params: &AssignmentParams) -> Assignment {
    let links = LinkSet::new(world);
    let n = links.len();
    let od = OdRows::new(world, demand);
    let mut searcher = FloatSearcher::new(car.node_count());

    let mut time: Vec<f64> = links.t0.clone();
    let (mut flow, _) = all_or_nothing(car, &od, &time, &mut searcher, n);
    let mut iterations = 1;
    let mut gap = f64::INFINITY;

    while iterations < params.max_iterations {
        for l in 0..n {
            time[l] = links.time(l, flow[l]);
        }
        let (target, shortest) = all_or_nothing(car, &od, &time, &mut searcher, n);
        let current: f64 = (0..n).map(|l| flow[l] * time[l]).sum();
        gap = if current > 0.0 {
            (current - shortest) / current
        } else {
            0.0
        };
        if gap < params.target_gap {
            break;
        }

        // Step size: where the objective's derivative along the direction is zero.
        let slope = |step: f64| -> f64 {
            (0..n)
                .map(|l| {
                    let d = target[l] - flow[l];
                    if d == 0.0 {
                        0.0
                    } else {
                        d * links.time(l, flow[l] + step * d)
                    }
                })
                .sum()
        };
        let step = if slope(1.0) <= 0.0 {
            1.0
        } else {
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..40 {
                let mid = 0.5 * (lo + hi);
                if slope(mid) > 0.0 { hi = mid } else { lo = mid }
            }
            0.5 * (lo + hi)
        };
        for l in 0..n {
            flow[l] += step * (target[l] - flow[l]);
        }
        iterations += 1;
    }

    for l in 0..n {
        time[l] = links.time(l, flow[l]);
    }
    let vehicle_hours = (0..n).map(|l| flow[l] * time[l]).sum::<f64>() / 3600.0;
    let vehicle_km = (0..n).map(|l| flow[l] * links.length_m[l]).sum::<f64>() / 1000.0;
    let max_volume_capacity = (0..n)
        .map(|l| flow[l] / links.capacity[l])
        .fold(0.0, f64::max);

    Assignment {
        summary: AssignmentSummary {
            iterations,
            relative_gap: if gap.is_finite() { gap } else { 0.0 },
            converged: gap < params.target_gap,
            vehicle_hours,
            vehicle_km,
            max_volume_capacity,
        },
        flow,
        time,
    }
}
