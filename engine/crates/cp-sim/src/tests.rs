//! Sanity tests on hand-built micro-worlds with answers worked out by hand,
//! plus determinism and plausibility checks on generated worlds.

use cp_core::{Seed, TravelTime};
use cp_world::{
    Bounds, District, DistrictId, DistrictKind, Facility, FacilityId, FacilityKind, LandUse,
    LineId, NodeId, Point, RoadClass, RoadId, RoadNode, RoadSegment, StopId, Street, StreetId,
    TransitLine, TransitMode, TransitStop, World, WorldMeta, WorldSize, Zone, ZoneId, check,
};
use cp_worldgen::{GeneratedWorld, WorldConfig};

use crate::access::Mode;
use crate::assign::{AssignmentParams, LinkSet, assign};
use crate::demand::Demand;
use crate::networks::{BOARDING_DS, DWELL_DS, Networks, link_id};
use crate::{Analysis, SimParams, compute};

// ------------------------------------------------------------ builder

struct Micro {
    world: World,
}

impl Micro {
    fn new(points: &[(i32, i32)]) -> Self {
        let nodes: Vec<RoadNode> = points
            .iter()
            .enumerate()
            .map(|(i, &(x, y))| RoadNode {
                id: NodeId::from_index(i),
                pos: Point::new(x, y),
            })
            .collect();
        let min = Point::new(
            nodes.iter().map(|n| n.pos.x).min().unwrap() - 100,
            nodes.iter().map(|n| n.pos.y).min().unwrap() - 100,
        );
        let max = Point::new(
            nodes.iter().map(|n| n.pos.x).max().unwrap() + 100,
            nodes.iter().map(|n| n.pos.y).max().unwrap() + 100,
        );
        Self {
            world: World {
                meta: WorldMeta {
                    city: "Nimbrook".into(),
                    seed: Seed::new(0).unwrap(),
                    size: WorldSize::Small,
                    generator_version: 0,
                    synthetic: true,
                    bounds: Bounds { min, max },
                },
                districts: vec![District {
                    id: DistrictId(0),
                    name: "Testholm".into(),
                    kind: DistrictKind::Centre,
                    center: Point::ORIGIN,
                }],
                nodes,
                streets: Vec::new(),
                roads: Vec::new(),
                zones: Vec::new(),
                facilities: Vec::new(),
                stops: Vec::new(),
                lines: Vec::new(),
                hubs: Vec::new(),
            },
        }
    }

    fn road(mut self, a: u32, b: u32, class: RoadClass) -> Self {
        let w = &mut self.world;
        let (pa, pb) = (w.nodes[a as usize].pos, w.nodes[b as usize].pos);
        let street = StreetId::from_index(w.streets.len());
        w.streets.push(Street {
            id: street,
            name: format!("Test Street {}", street.0),
            class,
        });
        w.roads.push(RoadSegment {
            id: RoadId::from_index(w.roads.len()),
            street,
            a: NodeId(a.min(b)),
            b: NodeId(a.max(b)),
            class,
            length_m: pa.distance(pb),
            lanes: class.lanes(),
            speed_kmh: class.speed_kmh(),
            capacity_vph: u32::from(class.lanes()) * class.lane_capacity_vph(),
        });
        self
    }

    fn zone(mut self, node: u32, land_use: LandUse, residents: u32, jobs: u32) -> Self {
        let w = &mut self.world;
        let c = w.nodes[node as usize].pos;
        let id = ZoneId::from_index(w.zones.len());
        w.zones.push(Zone {
            id,
            name: format!("Zone {}", id.0),
            district: DistrictId(0),
            land_use,
            access_node: NodeId(node),
            centroid: c,
            outline: vec![
                Point::new(c.x - 50, c.y - 50),
                Point::new(c.x + 50, c.y - 50),
                Point::new(c.x + 50, c.y + 50),
            ],
            residents,
            jobs,
        });
        self
    }

    fn facility(mut self, zone: u32, kind: FacilityKind) -> Self {
        let w = &mut self.world;
        let id = FacilityId::from_index(w.facilities.len());
        w.facilities.push(Facility {
            id,
            name: format!("Facility {}", id.0),
            kind,
            zone: ZoneId(zone),
            capacity: None,
        });
        self
    }

    fn line(mut self, mode: TransitMode, path: &[u32], stop_nodes: &[u32], headway_s: u32) -> Self {
        let w = &mut self.world;
        let mut stops = Vec::new();
        for &n in stop_nodes {
            let existing = w.stops.iter().find(|s| s.node.0 == n).map(|s| s.id);
            let id = existing.unwrap_or_else(|| {
                let id = StopId::from_index(w.stops.len());
                w.stops.push(TransitStop {
                    id,
                    name: format!("Stop {}", id.0),
                    node: NodeId(n),
                });
                id
            });
            stops.push(id);
        }
        let id = LineId::from_index(w.lines.len());
        w.lines.push(TransitLine {
            id,
            name: format!("Line {}", id.0),
            mode,
            path: path.iter().map(|&n| NodeId(n)).collect(),
            stops,
            headway_s,
            vehicle_capacity: 100,
        });
        self
    }

    fn build(self) -> World {
        let problems = check(&self.world);
        assert!(
            problems.is_empty(),
            "micro-world is inconsistent: {problems:#?}"
        );
        self.world
    }
}

fn access_time(world: &World, kind: FacilityKind, mode: Mode, zone: usize) -> TravelTime {
    let derived = compute(world, &SimParams::default());
    derived
        .accessibility
        .iter()
        .find(|t| t.kind == kind && t.mode == mode)
        .expect("table exists")
        .times[zone]
}

/// Three nodes in a row, 300 m apart, joined by local streets (30 km/h).
fn row_of_three() -> Micro {
    Micro::new(&[(0, 0), (300, 0), (600, 0)])
        .road(0, 1, RoadClass::Local)
        .road(1, 2, RoadClass::Local)
}

// ------------------------------------------------------------ accessibility

#[test]
fn walking_and_driving_times_are_exact() {
    let world = row_of_three()
        .zone(0, LandUse::Residential, 100, 0)
        .zone(2, LandUse::Commercial, 0, 50)
        .facility(1, FacilityKind::Hospital)
        .build();
    // 600 m on foot at 5 km/h = 432 s; by car at 30 km/h = 72 s.
    assert_eq!(
        access_time(&world, FacilityKind::Hospital, Mode::Walk, 0).deciseconds(),
        4_320
    );
    assert_eq!(
        access_time(&world, FacilityKind::Hospital, Mode::Car, 0).deciseconds(),
        720
    );
    // A zone holding the facility reaches it in no time.
    assert_eq!(
        access_time(&world, FacilityKind::Hospital, Mode::Car, 1),
        TravelTime::ZERO
    );
}

#[test]
fn the_nearest_facility_counts() {
    let world = Micro::new(&[(0, 0), (300, 0), (600, 0), (900, 0)])
        .road(0, 1, RoadClass::Local)
        .road(1, 2, RoadClass::Local)
        .road(2, 3, RoadClass::Local)
        .zone(0, LandUse::Commercial, 0, 10)
        .zone(1, LandUse::Residential, 100, 0)
        .zone(3, LandUse::Commercial, 0, 10)
        .facility(0, FacilityKind::School)
        .facility(2, FacilityKind::School)
        .build();
    // Zone 1 (node 1) is 300 m from the school at node 0 and 600 m from node 3.
    assert_eq!(
        access_time(&world, FacilityKind::School, Mode::Walk, 1).deciseconds(),
        2_160
    );
}

#[test]
fn missing_facilities_are_unreachable() {
    let world = row_of_three()
        .zone(0, LandUse::Residential, 100, 0)
        .zone(2, LandUse::Commercial, 0, 50)
        .build();
    assert_eq!(
        access_time(&world, FacilityKind::FireStation, Mode::Car, 0),
        TravelTime::UNREACHABLE
    );
}

#[test]
fn transit_beats_walking_on_a_long_trip_and_includes_the_wait() {
    // 3 km of avenue in ten 300 m steps, with a tram end to end.
    let points: Vec<(i32, i32)> = (0..=10).map(|i| (i * 300, 0)).collect();
    let mut micro = Micro::new(&points);
    for i in 0..10 {
        micro = micro.road(i, i + 1, RoadClass::Arterial);
    }
    let path: Vec<u32> = (0..=10).collect();
    let world = micro
        .line(TransitMode::Tram, &path, &[0, 10], 360)
        .zone(0, LandUse::Residential, 100, 0)
        .zone(10, LandUse::Commercial, 0, 50)
        .facility(1, FacilityKind::Hospital)
        .build();

    let walk = access_time(&world, FacilityKind::Hospital, Mode::Walk, 0).deciseconds();
    let transit = access_time(&world, FacilityKind::Hospital, Mode::Transit, 0).deciseconds();
    // Walking 3 km: 2,160 s. Tram: wait 180 s + board 30 s + ride (3 km at
    // 50 km/h = 216 s, x1.1 = 237.6 s) + dwell 20 s.
    assert_eq!(walk, 21_600);
    let ride = (2_160u32 * 11).div_ceil(10);
    assert_eq!(transit, 1_800 + BOARDING_DS + ride + DWELL_DS);
}

// ------------------------------------------------------------ assignment

/// Origin node 0 and destination node 3, joined by two routes via nodes 1 and 2.
fn two_routes(detour_m: i32) -> World {
    Micro::new(&[(0, 0), (500, 300), (500, -300 - detour_m), (1_000, 0)])
        .road(0, 1, RoadClass::Collector)
        .road(1, 3, RoadClass::Collector)
        .road(0, 2, RoadClass::Collector)
        .road(2, 3, RoadClass::Collector)
        .zone(0, LandUse::Residential, 1_000, 0)
        .zone(3, LandUse::Commercial, 0, 500)
        .build()
}

fn demand_between(world: &World, vph: f64) -> Demand {
    let z = world.zones.len();
    let mut car_vph = vec![0.0; z * z];
    car_vph[1] = vph; // zone 0 -> zone 1
    Demand {
        zones: z,
        car_vph,
        transit_pph: vec![0.0; z * z],
        walk_pph: vec![0.0; z * z],
    }
}

#[test]
fn identical_routes_split_the_traffic_evenly() {
    let world = two_routes(0);
    let networks = Networks::build(&world);
    let result = assign(
        &world,
        &networks.car,
        &demand_between(&world, 1_600.0),
        &AssignmentParams::default(),
    );
    let via_1 = result.flow[link_id(0, true) as usize];
    let via_2 = result.flow[link_id(2, true) as usize];
    assert!((via_1 + via_2 - 1_600.0).abs() < 1e-6, "{via_1} + {via_2}");
    assert!((via_1 - via_2).abs() / 1_600.0 < 1e-3, "{via_1} vs {via_2}");
    assert!(result.summary.converged);
}

#[test]
fn used_routes_have_equal_times_at_equilibrium() {
    // The lower route is longer, but congestion on the upper one pushes some
    // traffic onto it. At equilibrium both used routes take the same time.
    let world = two_routes(200);
    let networks = Networks::build(&world);
    let params = AssignmentParams {
        target_gap: 1e-7,
        max_iterations: 2_000,
    };
    let result = assign(
        &world,
        &networks.car,
        &demand_between(&world, 2_500.0),
        &params,
    );
    let links = LinkSet::new(&world);
    let route_time = |first: u32, second: u32| {
        let (l1, l2) = (
            link_id(first as usize, true) as usize,
            link_id(second as usize, true) as usize,
        );
        links.time(l1, result.flow[l1]) + links.time(l2, result.flow[l2])
    };
    let upper = route_time(0, 1);
    let lower = route_time(2, 3);
    let lower_flow = result.flow[link_id(2, true) as usize];
    assert!(
        lower_flow > 1.0,
        "the longer route should carry some traffic"
    );
    assert!(
        (upper - lower).abs() / upper < 1e-3,
        "upper {upper} s, lower {lower} s"
    );
}

#[test]
fn flow_is_conserved_at_every_node() {
    let generated = GeneratedWorld::new(WorldConfig {
        seed: Seed::new(3).unwrap(),
        size: WorldSize::Small,
    });
    let world = &generated.world;
    let stages = crate::Stages::run(world, &SimParams::default());
    let flow = &stages.assignment.flow;

    let mut net = vec![0.0f64; world.nodes.len()];
    for (r, road) in world.roads.iter().enumerate() {
        let ab = flow[link_id(r, true) as usize];
        let ba = flow[link_id(r, false) as usize];
        net[road.a.index()] += ba - ab;
        net[road.b.index()] += ab - ba;
    }
    // Inflow minus outflow equals what ends there minus what starts there.
    let z = world.zones.len();
    for (i, zone) in world.zones.iter().enumerate() {
        let ends: f64 = (0..z).map(|o| stages.demand.car_vph[o * z + i]).sum();
        let starts: f64 = (0..z).map(|d| stages.demand.car_vph[i * z + d]).sum();
        net[zone.access_node.index()] -= ends - starts;
    }
    let worst = net.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    assert!(worst < 1e-6, "flow imbalance of {worst} vehicles/h");
}

// ------------------------------------------------------------ transit loading

#[test]
fn riders_board_ride_and_alight_where_expected() {
    let points: Vec<(i32, i32)> = (0..=10).map(|i| (i * 300, 0)).collect();
    let mut micro = Micro::new(&points);
    for i in 0..10 {
        micro = micro.road(i, i + 1, RoadClass::Arterial);
    }
    let path: Vec<u32> = (0..=10).collect();
    let world = micro
        .line(TransitMode::Tram, &path, &[0, 5, 10], 360)
        .zone(0, LandUse::Residential, 1_000, 0)
        .zone(10, LandUse::Commercial, 0, 500)
        .build();
    let networks = Networks::build(&world);
    let mut demand = demand_between(&world, 0.0);
    demand.transit_pph[1] = 120.0;
    let flows = crate::transit_load::load(&world, &networks.transit, &demand);
    assert_eq!(flows.boardings, vec![120.0, 0.0, 0.0]);
    assert_eq!(flows.alightings, vec![0.0, 0.0, 120.0]);
    assert_eq!(flows.segment_load[0], vec![120.0, 120.0]);
    assert_eq!(flows.walked_instead, 0.0);
}

// ------------------------------------------------------------ generated worlds

fn analysis(seed: u64, size: WorldSize) -> (GeneratedWorld, Analysis) {
    let generated = GeneratedWorld::new(WorldConfig {
        seed: Seed::new(seed).unwrap(),
        size,
    });
    let derived = compute(&generated.world, &SimParams::default());
    let fingerprint = generated.fingerprint;
    (generated, Analysis::new(fingerprint, derived))
}

#[test]
fn demand_matches_trip_generation() {
    let (generated, a) = analysis(4, WorldSize::Small);
    let expected =
        generated.stats.residents as f64 * SimParams::default().demand.trips_per_resident;
    let d = a.derived.demand;
    assert!(
        (d.trips - expected).abs() / expected < 1e-9,
        "{} vs {expected}",
        d.trips
    );
    assert!(
        d.walk_trips > 0.0 && d.car_trips > 0.0 && d.transit_trips > 0.0,
        "{d:?}"
    );
}

#[test]
fn generated_worlds_converge_and_reach_every_hospital_by_car() {
    for seed in 0..8 {
        let (_, a) = analysis(seed, WorldSize::Small);
        assert!(
            a.derived.assignment.converged,
            "seed {seed}: {:?}",
            a.derived.assignment
        );
        let by_car = a
            .derived
            .accessibility
            .iter()
            .find(|t| t.kind == FacilityKind::Hospital && t.mode == Mode::Car)
            .unwrap();
        assert!(by_car.times.iter().all(|t| t.is_reachable()), "seed {seed}");
    }
}

#[test]
fn full_recompute_is_deterministic() {
    let (_, a) = analysis(42, WorldSize::Reference);
    let (_, b) = analysis(42, WorldSize::Reference);
    assert_eq!(a, b);
}

/// Golden fingerprints of derived state: floats included, these must match on
/// Linux and Windows (docs/PLAN.md S2). A deliberate model change updates
/// them in the same commit.
#[test]
fn golden_fingerprints() {
    let golden = [
        (1, WorldSize::Small, "40b4cac71cd68798c2fc410111258af4"),
        (42, WorldSize::Reference, "c025ae8afaf36ddf9b562210be273f15"),
    ];
    let actual: Vec<_> = golden
        .iter()
        .map(|&(seed, size, _)| analysis(seed, size).1.fingerprint.to_string())
        .collect();
    for ((seed, size, want), got) in golden.iter().zip(&actual) {
        assert_eq!(got, want, "{size:?} seed {seed}; all: {actual:?}");
    }
}
