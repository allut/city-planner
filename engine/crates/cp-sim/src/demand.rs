//! Peak-hour travel demand between zones.
//!
//! 1. **Skims:** zone-to-zone times by each mode (exact, integer).
//! 2. **Destination and mode choice** together, as one logit model. Each mode
//!    has a utility `U = constant − coefficient × minutes`. A destination's
//!    pull is `jobs × Σ_modes e^U`, each origin's trips are shared out in
//!    proportion to that, and a trip's mode shares are `e^U_m / Σ e^U`.
//!
//! The arithmetic is + − × ÷ in a fixed order plus the platform-independent
//! [`cp_core::math::exp`], so results are bit-identical everywhere (docs/PLAN.md S2).

use cp_core::math::exp;
use cp_world::World;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::graph::{Csr, Searcher, UNREACHABLE};
use crate::networks::Networks;

/// Demand model settings.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DemandParams {
    /// Peak-hour trips made per resident.
    pub trips_per_resident: f64,
    /// People per car.
    pub car_occupancy: f64,
    /// Utility lost per minute of travel by car or transit.
    pub time_coefficient: f64,
    /// Utility lost per minute of a trip walked all the way.
    pub walk_coefficient: f64,
    /// Parking and walking to the car, added to every car trip, in minutes.
    pub car_terminal_minutes: f64,
    /// Utility of transit relative to driving, before time is counted.
    pub transit_constant: f64,
    /// Utility of walking relative to driving, before time is counted.
    pub walk_constant: f64,
}

impl Default for DemandParams {
    fn default() -> Self {
        Self {
            trips_per_resident: 0.3,
            car_occupancy: 1.2,
            time_coefficient: 0.1,
            walk_coefficient: 0.1,
            car_terminal_minutes: 3.0,
            transit_constant: 1.2,
            walk_constant: 1.0,
        }
    }
}

impl DemandParams {
    /// `e^U` for each mode (walk, car, transit), 0 where a mode cannot make the trip.
    fn mode_weights(&self, walk: u32, car: u32, transit: u32) -> [f64; 3] {
        let w = |ds: u32, constant: f64, coefficient: f64, extra: f64| match minutes(ds) {
            Some(t) => exp(constant - coefficient * (t + extra)),
            None => 0.0,
        };
        [
            w(walk, self.walk_constant, self.walk_coefficient, 0.0),
            w(car, 0.0, self.time_coefficient, self.car_terminal_minutes),
            w(transit, self.transit_constant, self.time_coefficient, 0.0),
        ]
    }
}

/// Zone-to-zone times in deciseconds, row-major: `times[o * zones + d]`.
#[derive(Debug, Clone)]
pub struct Skim {
    pub zones: usize,
    pub times: Vec<u32>,
}

impl Skim {
    pub fn build(world: &World, graph: &Csr) -> Self {
        let zones = world.zones.len();
        let mut times = Vec::with_capacity(zones * zones);
        let mut searcher = Searcher::new(graph.node_count());
        for origin in &world.zones {
            let search = searcher.run(graph, &[origin.access_node.0]);
            times.extend(
                world
                    .zones
                    .iter()
                    .map(|d| search.time[d.access_node.index()]),
            );
        }
        Self { zones, times }
    }

    pub fn get(&self, origin: usize, dest: usize) -> u32 {
        self.times[origin * self.zones + dest]
    }
}

#[derive(Debug, Clone)]
pub struct Skims {
    pub walk: Skim,
    pub car: Skim,
    pub transit: Skim,
}

impl Skims {
    pub fn build(world: &World, networks: &Networks) -> Self {
        Self {
            walk: Skim::build(world, &networks.walk),
            car: Skim::build(world, &networks.car),
            transit: Skim::build(world, &networks.transit.graph),
        }
    }
}

/// Peak-hour flows between zones, row-major `[origin * zones + dest]`.
#[derive(Debug, Clone)]
pub struct Demand {
    pub zones: usize,
    /// Vehicles per hour.
    pub car_vph: Vec<f64>,
    /// Transit riders per hour.
    pub transit_pph: Vec<f64>,
    /// Walkers per hour.
    pub walk_pph: Vec<f64>,
}

/// Totals for display and checks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DemandSummary {
    /// Person trips in the peak hour.
    pub trips: f64,
    pub walk_trips: f64,
    pub car_trips: f64,
    pub transit_trips: f64,
    /// Cars on the road in the peak hour.
    pub vehicles: f64,
}

fn minutes(ds: u32) -> Option<f64> {
    (ds != UNREACHABLE).then(|| f64::from(ds) / 600.0)
}

impl Demand {
    pub fn build(world: &World, skims: &Skims, params: &DemandParams) -> Self {
        let zones = world.zones.len();
        let mut car_vph = vec![0.0; zones * zones];
        let mut transit_pph = vec![0.0; zones * zones];
        let mut walk_pph = vec![0.0; zones * zones];
        let mut modes = vec![[0.0; 3]; zones];
        let mut pull = vec![0.0; zones];

        for (o, origin) in world.zones.iter().enumerate() {
            let productions = f64::from(origin.residents) * params.trips_per_resident;
            if productions == 0.0 {
                continue;
            }
            let mut total = 0.0;
            for (d, dest) in world.zones.iter().enumerate() {
                pull[d] = 0.0;
                if d == o || dest.jobs == 0 {
                    continue;
                }
                modes[d] = params.mode_weights(
                    skims.walk.get(o, d),
                    skims.car.get(o, d),
                    skims.transit.get(o, d),
                );
                let sum = modes[d][0] + modes[d][1] + modes[d][2];
                pull[d] = f64::from(dest.jobs) * sum;
                total += pull[d];
            }
            if total == 0.0 {
                continue;
            }
            for d in 0..zones {
                if pull[d] == 0.0 {
                    continue;
                }
                let [w_walk, w_car, w_transit] = modes[d];
                let trips = productions * pull[d] / total;
                let sum = w_walk + w_car + w_transit;
                let i = o * zones + d;
                walk_pph[i] = trips * w_walk / sum;
                car_vph[i] = trips * w_car / sum / params.car_occupancy;
                transit_pph[i] = trips * w_transit / sum;
            }
        }
        Self {
            zones,
            car_vph,
            transit_pph,
            walk_pph,
        }
    }

    pub fn summary(&self, params: &DemandParams) -> DemandSummary {
        let sum = |v: &[f64]| v.iter().sum::<f64>();
        let vehicles = sum(&self.car_vph);
        let car_trips = vehicles * params.car_occupancy;
        let walk_trips = sum(&self.walk_pph);
        let transit_trips = sum(&self.transit_pph);
        DemandSummary {
            trips: walk_trips + car_trips + transit_trips,
            walk_trips,
            car_trips,
            transit_trips,
            vehicles,
        }
    }
}
