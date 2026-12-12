//! Accessibility: for every zone, the time to the nearest facility of each
//! kind, by each mode.
//!
//! One search per (kind, mode) runs backwards from all facilities of that kind
//! at once, so a zone's time is to whichever facility is nearest to it.

use cp_core::TravelTime;
use cp_world::{FacilityKind, World};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::graph::{Csr, Searcher, UNREACHABLE};
use crate::networks::Networks;

/// How a trip is made. `transit` includes walking to, from and between stops.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Walk,
    Car,
    Transit,
}

pub const MODES: [Mode; 3] = [Mode::Walk, Mode::Car, Mode::Transit];

pub const FACILITY_KINDS: [FacilityKind; 4] = [
    FacilityKind::Hospital,
    FacilityKind::School,
    FacilityKind::FireStation,
    FacilityKind::Park,
];

/// Travel time from each zone (by zone id) to the nearest facility of `kind` by `mode`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AccessTable {
    pub kind: FacilityKind,
    pub mode: Mode,
    /// Indexed by zone id. Free-flow driving and timetable transit times, so exact.
    pub times: Vec<TravelTime>,
}

/// Reversed networks, for searching from facilities back to zones.
#[derive(Debug, Clone)]
pub struct ReversedNetworks {
    walk: Csr,
    car: Csr,
    transit: Csr,
}

impl ReversedNetworks {
    pub fn new(networks: &Networks) -> Self {
        Self {
            walk: networks.walk.reversed(),
            car: networks.car.reversed(),
            transit: networks.transit.graph.reversed(),
        }
    }

    fn get(&self, mode: Mode) -> &Csr {
        match mode {
            Mode::Walk => &self.walk,
            Mode::Car => &self.car,
            Mode::Transit => &self.transit,
        }
    }
}

pub fn accessibility(world: &World, reversed: &ReversedNetworks) -> Vec<AccessTable> {
    let mut tables = Vec::with_capacity(FACILITY_KINDS.len() * MODES.len());
    for kind in FACILITY_KINDS {
        let mut sources: Vec<u32> = world
            .facilities
            .iter()
            .filter(|f| f.kind == kind)
            .map(|f| world.zones[f.zone.index()].access_node.0)
            .collect();
        sources.sort_unstable();
        sources.dedup();
        for mode in MODES {
            let graph = reversed.get(mode);
            let mut searcher = Searcher::new(graph.node_count());
            let search = searcher.run(graph, &sources);
            let times = world
                .zones
                .iter()
                .map(|z| {
                    let t = search.time[z.access_node.index()];
                    if t == UNREACHABLE {
                        TravelTime::UNREACHABLE
                    } else {
                        TravelTime::from_deciseconds(t)
                    }
                })
                .collect();
            tables.push(AccessTable { kind, mode, times });
        }
    }
    tables
}
