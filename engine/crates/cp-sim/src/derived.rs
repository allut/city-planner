//! Everything computed from a world, in one serializable value.

use cp_core::Fingerprint;
use cp_world::{HubId, LineId, RoadId, StopId, World};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::access::{AccessTable, ReversedNetworks, accessibility};
use crate::assign::{Assignment, AssignmentParams, AssignmentSummary, assign};
use crate::demand::{Demand, DemandParams, DemandSummary, Skims};
use crate::networks::{Networks, link_id};
use crate::transit_load::{TransitFlows, load};

/// Model settings. The defaults are what the app uses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SimParams {
    pub demand: DemandParams,
    pub assignment: AssignmentParams,
}

/// Peak-hour traffic on one road, both directions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RoadLoad {
    pub road: RoadId,
    /// Vehicles per hour from `a` to `b`.
    pub flow_ab: f64,
    pub flow_ba: f64,
    /// Congested travel time from `a` to `b`, seconds.
    pub time_ab_s: f64,
    pub time_ba_s: f64,
    /// The busier direction's volume-to-capacity ratio.
    pub volume_capacity: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StopLoad {
    pub stop: StopId,
    /// Riders boarding per hour.
    pub boardings: f64,
    pub alightings: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LineLoad {
    pub line: LineId,
    /// Riders the line can carry past a point per hour.
    pub capacity_pph: f64,
    /// Riders on board between consecutive stops, per hour.
    pub segment_loads: Vec<f64>,
    pub peak_load: f64,
    /// `peak_load / capacity_pph`.
    pub peak_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HubLoad {
    pub hub: HubId,
    /// Boardings plus alightings at the hub's stops per hour.
    pub passengers: f64,
    pub passenger_limit: u32,
    /// `passengers / passenger_limit`.
    pub ratio: f64,
}

/// The state derived from a world: what its layout means for the people in it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DerivedState {
    /// One table per (facility kind, mode). Exact integer times.
    pub accessibility: Vec<AccessTable>,
    pub demand: DemandSummary,
    pub assignment: AssignmentSummary,
    /// Indexed by road id.
    pub roads: Vec<RoadLoad>,
    /// Indexed by stop id.
    pub stops: Vec<StopLoad>,
    /// Indexed by line id.
    pub lines: Vec<LineLoad>,
    /// Indexed by hub id.
    pub hubs: Vec<HubLoad>,
    /// Riders for whom walking all the way beat taking transit.
    pub transit_walked_instead: f64,
}

/// A world's derived state and its fingerprint, as served to clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Analysis {
    /// Fingerprint of the world this was computed from.
    pub world: Fingerprint,
    pub derived: DerivedState,
    /// Fingerprint of `derived`: identical for the same world on every machine.
    pub fingerprint: Fingerprint,
    /// Always true: the analysis describes a made-up city (docs/PLAN.md S3).
    pub synthetic: bool,
}

impl Analysis {
    pub fn new(world: Fingerprint, derived: DerivedState) -> Self {
        Self {
            world,
            fingerprint: Fingerprint::of(&derived),
            derived,
            synthetic: cp_core::SYNTHETIC,
        }
    }
}

/// The intermediate results of a full recompute, kept for inspection and benchmarks.
#[derive(Debug, Clone)]
pub struct Stages {
    pub networks: Networks,
    pub reversed: ReversedNetworks,
    pub access: Vec<AccessTable>,
    pub skims: Skims,
    pub demand: Demand,
    pub assignment: Assignment,
    pub transit: TransitFlows,
}

/// Each stage of a full recompute as a separate step, so the CLI can time them.
pub mod stage {
    use super::*;

    pub fn networks(world: &World) -> (Networks, ReversedNetworks) {
        let networks = Networks::build(world);
        let reversed = ReversedNetworks::new(&networks);
        (networks, reversed)
    }

    pub fn access(world: &World, reversed: &ReversedNetworks) -> Vec<AccessTable> {
        accessibility(world, reversed)
    }

    pub fn skims(world: &World, networks: &Networks) -> Skims {
        Skims::build(world, networks)
    }

    pub fn demand(world: &World, skims: &Skims, params: &SimParams) -> Demand {
        Demand::build(world, skims, &params.demand)
    }

    pub fn traffic(
        world: &World,
        networks: &Networks,
        demand: &Demand,
        params: &SimParams,
    ) -> Assignment {
        assign(world, &networks.car, demand, &params.assignment)
    }

    pub fn transit(world: &World, networks: &Networks, demand: &Demand) -> TransitFlows {
        load(world, &networks.transit, demand)
    }
}

impl Stages {
    pub fn run(world: &World, params: &SimParams) -> Self {
        let (networks, reversed) = stage::networks(world);
        let access = stage::access(world, &reversed);
        let skims = stage::skims(world, &networks);
        let demand = stage::demand(world, &skims, params);
        let assignment = stage::traffic(world, &networks, &demand, params);
        let transit = stage::transit(world, &networks, &demand);
        Self {
            networks,
            reversed,
            access,
            skims,
            demand,
            assignment,
            transit,
        }
    }

    pub fn summarize(&self, world: &World, params: &SimParams) -> DerivedState {
        let a = &self.assignment;
        let roads = world
            .roads
            .iter()
            .enumerate()
            .map(|(r, road)| {
                let (ab, ba) = (link_id(r, true) as usize, link_id(r, false) as usize);
                let cap = f64::from(road.capacity_vph);
                RoadLoad {
                    road: road.id,
                    flow_ab: a.flow[ab],
                    flow_ba: a.flow[ba],
                    time_ab_s: a.time[ab],
                    time_ba_s: a.time[ba],
                    volume_capacity: a.flow[ab].max(a.flow[ba]) / cap,
                }
            })
            .collect();

        let stops = world
            .stops
            .iter()
            .map(|s| StopLoad {
                stop: s.id,
                boardings: self.transit.boardings[s.id.index()],
                alightings: self.transit.alightings[s.id.index()],
            })
            .collect::<Vec<_>>();

        let lines = world
            .lines
            .iter()
            .map(|line| {
                let segment_loads = self.transit.segment_load[line.id.index()].clone();
                let capacity_pph =
                    f64::from(line.vehicle_capacity) * 3600.0 / f64::from(line.headway_s);
                let peak_load = segment_loads.iter().copied().fold(0.0, f64::max);
                LineLoad {
                    line: line.id,
                    capacity_pph,
                    peak_ratio: peak_load / capacity_pph,
                    peak_load,
                    segment_loads,
                }
            })
            .collect();

        let hubs = world
            .hubs
            .iter()
            .map(|hub| {
                let passengers = hub
                    .stops
                    .iter()
                    .map(|s| self.transit.boardings[s.index()] + self.transit.alightings[s.index()])
                    .sum::<f64>();
                HubLoad {
                    hub: hub.id,
                    passengers,
                    passenger_limit: hub.passenger_limit,
                    ratio: passengers / f64::from(hub.passenger_limit),
                }
            })
            .collect();

        DerivedState {
            accessibility: self.access.clone(),
            demand: self.demand.summary(&params.demand),
            assignment: a.summary,
            roads,
            stops,
            lines,
            hubs,
            transit_walked_instead: self.transit.walked_instead,
        }
    }
}

/// A full recompute: every derived value, from scratch.
pub fn compute(world: &World, params: &SimParams) -> DerivedState {
    Stages::run(world, params).summarize(world, params)
}
