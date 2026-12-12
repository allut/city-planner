//! Transit loading: every rider takes the fastest walk-and-ride path (all or
//! nothing; vehicles have no crowding penalty yet). The result is boardings and
//! alightings per stop and riders on each segment of each line.

use cp_world::{StopId, World};

use crate::demand::Demand;
use crate::graph::{NO_EDGE, Searcher};
use crate::networks::{TransitEdge, TransitNetwork};

#[derive(Debug, Clone)]
pub struct TransitFlows {
    /// Riders boarding at each stop per hour (by stop id).
    pub boardings: Vec<f64>,
    pub alightings: Vec<f64>,
    /// Riders on board between stop `pos` and `pos + 1` of each line, per hour.
    pub segment_load: Vec<Vec<f64>>,
    /// Riders whose fastest "transit" path was walking all the way.
    pub walked_instead: f64,
}

pub fn load(world: &World, net: &TransitNetwork, demand: &Demand) -> TransitFlows {
    let z = demand.zones;
    let mut flows = TransitFlows {
        boardings: vec![0.0; world.stops.len()],
        alightings: vec![0.0; world.stops.len()],
        segment_load: world
            .lines
            .iter()
            .map(|l| vec![0.0; l.stops.len().saturating_sub(1)])
            .collect(),
        walked_instead: 0.0,
    };
    let mut searcher = Searcher::new(net.graph.node_count());
    let mut pending = vec![0.0; net.graph.node_count()];
    let mut rode = vec![false; net.graph.node_count()];

    for (o, origin) in world.zones.iter().enumerate() {
        let row = &demand.transit_pph[o * z..(o + 1) * z];
        if row.iter().all(|&v| v == 0.0) {
            continue;
        }
        let search = searcher.run(&net.graph, &[origin.access_node.0]);

        // Did the fastest path to each node use a vehicle? Settlement order
        // guarantees a node's predecessor is decided first.
        for &v in &search.order {
            let pred = search.pred[v as usize];
            rode[v as usize] = pred != NO_EDGE && {
                let e = net.graph.edge(pred);
                rode[e.from as usize] || !matches!(net.kinds[e.tag as usize], TransitEdge::Walk)
            };
        }

        for (d, dest) in world.zones.iter().enumerate() {
            let riders = row[d];
            if riders > 0.0 && search.pred[dest.access_node.index()] != NO_EDGE {
                pending[dest.access_node.index()] += riders;
                if !rode[dest.access_node.index()] {
                    flows.walked_instead += riders;
                }
            }
        }

        for &v in search.order.iter().rev() {
            let amount = pending[v as usize];
            if amount == 0.0 {
                continue;
            }
            pending[v as usize] = 0.0;
            let pred = search.pred[v as usize];
            if pred == NO_EDGE {
                continue;
            }
            let edge = net.graph.edge(pred);
            let stop_at = |line: cp_world::LineId, pos: u32| -> StopId {
                world.lines[line.index()].stops[pos as usize]
            };
            match net.kinds[edge.tag as usize] {
                TransitEdge::Walk => {}
                TransitEdge::Board { line, pos } => {
                    flows.boardings[stop_at(line, pos).index()] += amount;
                }
                TransitEdge::Ride { line, pos } => {
                    flows.segment_load[line.index()][pos as usize] += amount;
                }
                TransitEdge::Alight { line, pos } => {
                    flows.alightings[stop_at(line, pos).index()] += amount;
                }
            }
            pending[edge.from as usize] += amount;
        }
    }
    flows
}
