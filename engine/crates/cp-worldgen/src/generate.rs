//! The world generator.
//!
//! Stages run in a fixed order, and each draws from its own named RNG stream,
//! so changing one stage never reshuffles another's randomness:
//!
//! 1. **Lattice:** a jittered grid of points inside an irregular, roughly round outline.
//! 2. **Roads:** grid edges, classed by line (every 6th an avenue, every 3rd a
//!    collector). Some local streets are dropped, and only the largest connected
//!    piece is kept.
//! 3. **Districts:** seeded centres at least 42% of the city radius apart; the
//!    first is the centre, and the outer district with the most zones is industrial.
//! 4. **Zones:** square blocks of lattice cells (600 m across), each belonging
//!    to its nearest district centre.
//! 5. **Land use:** commercial at the core and district centres, industry across
//!    the industrial district, scattered parks, homes elsewhere.
//! 6. **Population and jobs:** weighted by density, apportioned to exact totals.
//! 7. **Facilities:** greedy p-median placement for hospitals, schools and fire
//!    stations, so population-weighted distance stays low; one park per park zone.
//! 8. **Transit:** tram and bus lines on fastest road routes between district
//!    terminals, through the centre or around it. Stops sit at intersections,
//!    and stops served by many lines become interchange hubs.
//!
//! There is no floating-point arithmetic anywhere in the generator.

use std::cmp::Ordering;
use std::collections::BTreeMap;

use cp_core::{Seed, SeedRng};
use cp_world::{
    Bounds, District, DistrictId, DistrictKind, Facility, FacilityId, FacilityKind, Hub, HubId,
    LandUse, LineId, NodeId, Point, RoadClass, RoadGraph, RoadId, RoadNode, RoadSegment, StopId,
    Street, StreetId, TransitLine, TransitMode, TransitStop, World, WorldMeta, WorldSize, Zone,
    ZoneId,
};

use crate::names::{ARTERIAL_TYPES, CITY_NAME, COLLECTOR_TYPES, LOCAL_TYPES, NameGen};

/// Bump when a change alters the world generated for an existing seed, and
/// update the golden fingerprints in the same commit.
pub const GENERATOR_VERSION: u32 = 2;

/// The inputs that fully determine a world.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorldConfig {
    pub seed: Seed,
    pub size: WorldSize,
}

struct Params {
    /// Lattice points per side; odd, so the centre is a lattice point.
    grid: i32,
    /// Metres between lattice points.
    spacing: i32,
    /// Lattice cells along each side of a zone; even, so a zone's centre is a lattice point.
    zone_cells: i32,
    residents: u32,
    districts: usize,
    trams: usize,
    buses: usize,
}

fn params(size: WorldSize) -> Params {
    match size {
        WorldSize::Small => Params {
            grid: 13,
            spacing: 300,
            zone_cells: 2,
            residents: 6_000,
            districts: 4,
            trams: 1,
            buses: 3,
        },
        WorldSize::Reference => Params {
            // About 5,000 road segments on 150 m blocks; zones stay 600 m across.
            grid: 63,
            spacing: 150,
            zone_cells: 4,
            residents: 50_000,
            districts: 9,
            trams: 2,
            buses: 7,
        },
    }
}

fn stream(seed: Seed, stage: &str) -> SeedRng {
    SeedRng::stream(seed, &format!("worldgen/v{GENERATOR_VERSION}/{stage}"))
}

fn to_i32(v: u64) -> i32 {
    i32::try_from(v).expect("generator coordinates fit in i32")
}

/// Generates the world for `config`. Same config, same world, byte for byte.
pub fn generate(config: WorldConfig) -> World {
    let p = params(config.size);
    let seed = config.seed;

    let lattice = Lattice::build(&p, seed);
    let (mut world, node_of) = build_roads(&lattice, seed, config);
    let graph = RoadGraph::new(&world);

    place_districts(&mut world, &p, seed);
    place_zones(&mut world, &lattice, &node_of, &p);
    assign_land_use(&mut world, &p, seed);
    distribute_population(&mut world, &p, seed);
    let mut places = NameGen::new(stream(seed, "names/places"));
    name_districts_and_zones(&mut world, &p, &mut places);
    place_facilities(&mut world, &p, &mut places);
    build_transit(&mut world, &graph, &p, seed);

    world.meta.bounds = bounds(&world);
    world
}

// ---------------------------------------------------------------- lattice

struct Lattice {
    g: i32,
    pos: Vec<Point>,
    inside: Vec<bool>,
}

impl Lattice {
    fn idx(&self, i: i32, j: i32) -> usize {
        usize::try_from(j * self.g + i).expect("lattice index is non-negative")
    }

    fn build(p: &Params, seed: Seed) -> Self {
        let g = p.grid;
        let c = g / 2;
        let half = c * p.spacing;
        let jitter = u64::try_from(p.spacing / 6).expect("positive spacing");

        let mut rng = stream(seed, "lattice");
        let mut pos = Vec::with_capacity((g * g) as usize);
        for j in 0..g {
            for i in 0..g {
                let jx = to_i32(rng.range_inclusive(0, 2 * jitter)) - to_i32(jitter);
                let jy = to_i32(rng.range_inclusive(0, 2 * jitter)) - to_i32(jitter);
                pos.push(Point::new(
                    i * p.spacing - half + jx,
                    j * p.spacing - half + jy,
                ));
            }
        }

        // Irregular outline: each row's half-width is the circle's, scaled by a
        // smoothed random factor of 85-100%.
        let mut outline = stream(seed, "outline");
        let raw: Vec<i64> = (0..g).map(|_| 850 + outline.below(151) as i64).collect();
        let r2 = i64::from(half) * i64::from(half);
        let mut inside = vec![false; (g * g) as usize];
        for j in 0..g {
            let prev = raw[(j - 1).max(0) as usize];
            let next = raw[(j + 1).min(g - 1) as usize];
            let factor = (prev + 2 * raw[j as usize] + next) / 4;
            let dy = i64::from((j - c) * p.spacing);
            if dy * dy > r2 {
                continue;
            }
            let half_width = (r2 - dy * dy).unsigned_abs().isqrt() as i64 * factor / 1_000;
            for i in 0..g {
                let dx = i64::from((i - c) * p.spacing);
                inside[(j * g + i) as usize] = dx.abs() <= half_width;
            }
        }
        Self { g, pos, inside }
    }
}

// ---------------------------------------------------------------- roads

fn class_of_line(k: i32, c: i32) -> RoadClass {
    let offset = (k - c).rem_euclid(6);
    if offset == 0 {
        RoadClass::Arterial
    } else if offset == 3 {
        RoadClass::Collector
    } else {
        RoadClass::Local
    }
}

/// Union-find over lattice indexes.
struct Dsu(Vec<usize>);

impl Dsu {
    fn find(&mut self, mut x: usize) -> usize {
        while self.0[x] != x {
            self.0[x] = self.0[self.0[x]];
            x = self.0[x];
        }
        x
    }

    fn union(&mut self, a: usize, b: usize) {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra != rb {
            // The smaller index becomes the root, so roots are deterministic.
            let (lo, hi) = if ra < rb { (ra, rb) } else { (rb, ra) };
            self.0[hi] = lo;
        }
    }
}

/// (lattice a, lattice b, horizontal?, line index)
type Edge = (usize, usize, bool, i32);

/// Builds nodes, streets and roads. Also returns, for each lattice point, the
/// node it became (if it survived pruning).
fn build_roads(lattice: &Lattice, seed: Seed, config: WorldConfig) -> (World, Vec<Option<NodeId>>) {
    let g = lattice.g;
    let c = g / 2;

    let mut edges: Vec<Edge> = Vec::new();
    for j in 0..g {
        for i in 0..g - 1 {
            let (a, b) = (lattice.idx(i, j), lattice.idx(i + 1, j));
            if lattice.inside[a] && lattice.inside[b] {
                edges.push((a, b, true, j));
            }
        }
    }
    for j in 0..g - 1 {
        for i in 0..g {
            let (a, b) = (lattice.idx(i, j), lattice.idx(i, j + 1));
            if lattice.inside[a] && lattice.inside[b] {
                edges.push((a, b, false, i));
            }
        }
    }

    // Drop about one local street in eight, for a less regular network.
    let mut prune = stream(seed, "prune");
    edges.retain(|&(_, _, _, k)| class_of_line(k, c) != RoadClass::Local || !prune.chance(1, 8));

    // Keep the largest connected piece (ties: the one with the smallest index).
    let n = (g * g) as usize;
    let mut dsu = Dsu((0..n).collect());
    for &(a, b, _, _) in &edges {
        dsu.union(a, b);
    }
    let mut size = vec![0usize; n];
    let mut has_edge = vec![false; n];
    for &(a, b, _, _) in &edges {
        has_edge[a] = true;
        has_edge[b] = true;
    }
    for (v, _) in has_edge.iter().enumerate().filter(|(_, has)| **has) {
        size[dsu.find(v)] += 1;
    }
    let biggest = (0..n)
        .max_by(|&x, &y| size[x].cmp(&size[y]).then(y.cmp(&x)))
        .expect("lattice is non-empty");

    let mut node_of = vec![None; n];
    let mut nodes = Vec::new();
    for v in 0..n {
        if has_edge[v] && dsu.find(v) == biggest {
            let id = NodeId::from_index(nodes.len());
            node_of[v] = Some(id);
            nodes.push(RoadNode {
                id,
                pos: lattice.pos[v],
            });
        }
    }

    // Streets: one per lattice line that kept at least one segment.
    let mut street_names = NameGen::new(stream(seed, "names/streets"));
    let mut street_of: BTreeMap<(bool, i32), StreetId> = BTreeMap::new();
    let mut streets = Vec::new();
    let mut roads = Vec::new();
    for &(a, b, horizontal, k) in &edges {
        let (Some(na), Some(nb)) = (node_of[a], node_of[b]) else {
            continue;
        };
        let class = class_of_line(k, c);
        let street = *street_of.entry((horizontal, k)).or_insert_with(|| {
            let id = StreetId::from_index(streets.len());
            let types = match class {
                RoadClass::Arterial => ARTERIAL_TYPES,
                RoadClass::Collector => COLLECTOR_TYPES,
                RoadClass::Local => LOCAL_TYPES,
            };
            streets.push(Street {
                id,
                name: street_names.street(types),
                class,
            });
            id
        });
        let length_m = lattice.pos[a].distance(lattice.pos[b]).max(1);
        roads.push(RoadSegment {
            id: RoadId::from_index(roads.len()),
            street,
            a: na.min(nb),
            b: na.max(nb),
            class,
            length_m,
            lanes: class.lanes(),
            speed_kmh: class.speed_kmh(),
            capacity_vph: u32::from(class.lanes()) * class.lane_capacity_vph(),
        });
    }

    let world = World {
        meta: WorldMeta {
            city: CITY_NAME.to_owned(),
            seed: config.seed,
            size: config.size,
            generator_version: GENERATOR_VERSION,
            synthetic: cp_core::SYNTHETIC,
            bounds: Bounds {
                min: Point::ORIGIN,
                max: Point::ORIGIN,
            },
        },
        districts: Vec::new(),
        nodes,
        streets,
        roads,
        zones: Vec::new(),
        facilities: Vec::new(),
        stops: Vec::new(),
        lines: Vec::new(),
        hubs: Vec::new(),
    };
    (world, node_of)
}

// ---------------------------------------------------------------- districts

/// A zone's side length in metres.
fn zone_width(p: &Params) -> i32 {
    p.spacing * p.zone_cells
}

fn radius(p: &Params) -> i64 {
    i64::from((p.grid / 2) * p.spacing)
}

fn place_districts(world: &mut World, p: &Params, seed: Seed) {
    let r = radius(p);
    let reach = r * 85 / 100;
    let min_gap = r * 42 / 100;
    let min_gap_sq = u64::try_from(min_gap * min_gap).expect("positive");
    let mut rng = stream(seed, "districts");

    let mut centers = vec![Point::ORIGIN];
    for _ in 0..4_000 {
        if centers.len() == p.districts {
            break;
        }
        let span = u64::try_from(2 * reach).expect("positive");
        let x = to_i32(rng.below(span + 1)) - to_i32(u64::try_from(reach).expect("positive"));
        let y = to_i32(rng.below(span + 1)) - to_i32(u64::try_from(reach).expect("positive"));
        let candidate = Point::new(x, y);
        let reach_sq = u64::try_from(reach * reach).expect("positive");
        if candidate.distance_sq(Point::ORIGIN) <= reach_sq
            && centers
                .iter()
                .all(|c| c.distance_sq(candidate) >= min_gap_sq)
        {
            centers.push(candidate);
        }
    }

    // The industrial district is chosen once zones exist (see assign_land_use).
    world.districts = centers
        .into_iter()
        .enumerate()
        .map(|(i, center)| District {
            id: DistrictId::from_index(i),
            name: String::new(),
            kind: if i == 0 {
                DistrictKind::Centre
            } else {
                DistrictKind::Residential
            },
            center,
        })
        .collect();
}

fn nearest_district(world: &World, p: Point) -> DistrictId {
    world
        .districts
        .iter()
        .min_by_key(|d| (d.center.distance_sq(p), d.id))
        .expect("at least the centre district exists")
        .id
}

// ---------------------------------------------------------------- zones

fn place_zones(world: &mut World, lattice: &Lattice, node_of: &[Option<NodeId>], p: &Params) {
    let z = p.zone_cells;
    let blocks = (p.grid - 1) / z;
    for zj in 0..blocks {
        for zi in 0..blocks {
            let (i0, j0) = (z * zi, z * zj);
            let corners = [(i0, j0), (i0 + z, j0), (i0 + z, j0 + z), (i0, j0 + z)];
            // Edge blocks count if at least three corners are inside the outline.
            let inside = corners
                .iter()
                .filter(|&&(i, j)| lattice.inside[lattice.idx(i, j)])
                .count();
            if inside < 3 {
                continue;
            }
            let Some(access) = node_of[lattice.idx(i0 + z / 2, j0 + z / 2)] else {
                continue;
            };
            let centroid = world.nodes[access.index()].pos;
            world.zones.push(Zone {
                id: ZoneId::from_index(world.zones.len()),
                name: String::new(),
                district: nearest_district(world, centroid),
                land_use: LandUse::Residential,
                access_node: access,
                centroid,
                outline: corners
                    .iter()
                    .map(|&(i, j)| lattice.pos[lattice.idx(i, j)])
                    .collect(),
                residents: 0,
                jobs: 0,
            });
        }
    }
}

/// Distance from the centre in thousandths of the city radius, capped at 1000.
fn centrality(p: &Params, point: Point) -> u64 {
    let r = u64::try_from(radius(p)).expect("positive");
    (u64::from(point.distance(Point::ORIGIN)) * 1_000 / r).min(1_000)
}

/// Land use that clusters the way cities do: commercial at the core and around
/// each district's centre, industry across the industrial district, parks
/// scattered, homes everywhere else.
fn assign_land_use(world: &mut World, p: &Params, seed: Seed) {
    // The outer district with the most zones becomes industrial, so industry
    // always has room (ties: the lower id).
    let mut zone_count = vec![0usize; world.districts.len()];
    for zone in &world.zones {
        zone_count[zone.district.index()] += 1;
    }
    if let Some(industrial) = world
        .districts
        .iter()
        .filter(|d| d.kind != DistrictKind::Centre)
        .max_by(|a, b| {
            zone_count[a.id.index()]
                .cmp(&zone_count[b.id.index()])
                .then(b.id.cmp(&a.id))
        })
        .map(|d| d.id)
    {
        world.districts[industrial.index()].kind = DistrictKind::Industrial;
    }

    let mut rng = stream(seed, "land_use");
    // "Near a district centre" is within about one zone width.
    let near_centre = u32::try_from(zone_width(p) * 11 / 10).expect("positive");
    for zone in &mut world.zones {
        let district = &world.districts[zone.district.index()];
        let from_core = centrality(p, zone.centroid);
        let from_local_centre = zone.centroid.distance(district.center);
        let roll = rng.below(100);
        zone.land_use = match district.kind {
            DistrictKind::Centre if from_core < 220 => match roll {
                0..85 => LandUse::Commercial,
                _ => LandUse::Residential,
            },
            DistrictKind::Centre => match roll {
                0..12 => LandUse::Park,
                12..22 => LandUse::Commercial,
                _ => LandUse::Residential,
            },
            _ if from_local_centre <= near_centre => match roll {
                0..65 => LandUse::Commercial,
                _ => LandUse::Residential,
            },
            DistrictKind::Industrial => match roll {
                0..80 => LandUse::Industrial,
                80..88 => LandUse::Park,
                _ => LandUse::Residential,
            },
            _ => match roll {
                0..11 => LandUse::Park,
                _ => LandUse::Residential,
            },
        };
    }

    // Every land use appears at least once, converted from a residential zone.
    for wanted in [LandUse::Commercial, LandUse::Industrial, LandUse::Park] {
        if world.zones.iter().any(|z| z.land_use == wanted) {
            continue;
        }
        let residential: Vec<usize> = (0..world.zones.len())
            .filter(|&i| world.zones[i].land_use == LandUse::Residential)
            .collect();
        if let Some(&i) = rng.pick(&residential) {
            world.zones[i].land_use = wanted;
        }
    }
}

/// Splits `total` in proportion to `weights` with whole numbers that add up
/// exactly (largest remainder; ties go to the lower index).
fn apportion(total: u32, weights: &[u64]) -> Vec<u32> {
    let sum: u128 = weights.iter().map(|&w| u128::from(w)).sum();
    if sum == 0 {
        return vec![0; weights.len()];
    }
    let mut shares = Vec::with_capacity(weights.len());
    let mut remainders = Vec::with_capacity(weights.len());
    for (i, &w) in weights.iter().enumerate() {
        let exact = u128::from(total) * u128::from(w);
        shares.push(u32::try_from(exact / sum).expect("share fits in u32"));
        remainders.push((exact % sum, i));
    }
    let given: u32 = shares.iter().sum();
    remainders.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    for &(_, i) in remainders.iter().take((total - given) as usize) {
        shares[i] += 1;
    }
    shares
}

fn distribute_population(world: &mut World, p: &Params, seed: Seed) {
    let mut rng = stream(seed, "population");
    let mut resident_w = Vec::with_capacity(world.zones.len());
    let mut job_w = Vec::with_capacity(world.zones.len());
    for zone in &world.zones {
        let d = centrality(p, zone.centroid);
        let jitter = 800 + rng.below(401);
        resident_w.push(match zone.land_use {
            LandUse::Residential => (1_100 - d) * jitter,
            _ => 0,
        });
        job_w.push(match zone.land_use {
            LandUse::Commercial => 3 * (1_300 - d) * jitter,
            LandUse::Industrial => 2 * 800 * jitter,
            LandUse::Residential => 100 * jitter,
            LandUse::Park => 0,
        });
    }
    let residents = apportion(p.residents, &resident_w);
    let jobs = apportion(p.residents * 55 / 100, &job_w);
    for (zone, (r, j)) in world.zones.iter_mut().zip(residents.into_iter().zip(jobs)) {
        zone.residents = r;
        zone.jobs = j;
    }
}

// ---------------------------------------------------------------- names

/// "North", "South-East"... from integer comparisons only (no atan2).
fn compass(dx: i64, dy: i64) -> &'static str {
    let (ax, ay) = (dx.abs(), dy.abs());
    // tan(67.5°) ≈ 2.414
    if ay * 1_000 > ax * 2_414 {
        if dy > 0 { "North" } else { "South" }
    } else if ax * 1_000 > ay * 2_414 {
        if dx > 0 { "East" } else { "West" }
    } else {
        match (dx > 0, dy > 0) {
            (true, true) => "North-East",
            (false, true) => "North-West",
            (true, false) => "South-East",
            (false, false) => "South-West",
        }
    }
}

fn name_districts_and_zones(world: &mut World, p: &Params, places: &mut NameGen) {
    for district in &mut world.districts {
        district.name = places.place();
    }
    let central_sq = u64::try_from(i64::from(zone_width(p)) * 3 / 4)
        .expect("positive")
        .pow(2);
    for zone in &mut world.zones {
        let district = &world.districts[zone.district.index()];
        let dx = i64::from(zone.centroid.x) - i64::from(district.center.x);
        let dy = i64::from(zone.centroid.y) - i64::from(district.center.y);
        let part = if zone.centroid.distance_sq(district.center) <= central_sq {
            "Central"
        } else {
            compass(dx, dy)
        };
        zone.name = places.exact(format!("{} {part}", district.name));
    }
}

// ---------------------------------------------------------------- facilities

/// Greedy p-median: repeatedly picks the candidate zone that most reduces the
/// population-weighted distance to the nearest chosen zone.
fn p_median(world: &World, k: usize) -> Vec<ZoneId> {
    let candidates: Vec<&Zone> = world
        .zones
        .iter()
        .filter(|z| matches!(z.land_use, LandUse::Residential | LandUse::Commercial))
        .collect();
    let mut best = vec![u64::MAX; world.zones.len()];
    let mut chosen = Vec::new();
    for _ in 0..k {
        let pick = candidates
            .iter()
            .filter(|c| !chosen.contains(&c.id))
            .map(|c| {
                let cost: u64 = world
                    .zones
                    .iter()
                    .map(|z| {
                        let d = u64::from(z.centroid.distance(c.centroid));
                        u64::from(z.residents) * d.min(best[z.id.index()])
                    })
                    .sum();
                (cost, c.id)
            })
            .min();
        let Some((_, id)) = pick else { break };
        let at = world.zones[id.index()].centroid;
        for z in &world.zones {
            let d = u64::from(z.centroid.distance(at));
            best[z.id.index()] = best[z.id.index()].min(d);
        }
        chosen.push(id);
    }
    chosen
}

fn round_up(v: u32, step: u32) -> u32 {
    v.div_ceil(step) * step
}

fn place_facilities(world: &mut World, p: &Params, places: &mut NameGen) {
    let residents = p.residents;
    let plan = [
        (
            FacilityKind::Hospital,
            (residents / 25_000).max(1),
            "Hospital",
        ),
        (FacilityKind::School, (residents / 5_000).max(1), "School"),
        (
            FacilityKind::FireStation,
            (residents / 15_000).max(1),
            "Fire Station",
        ),
    ];
    let mut facilities = Vec::new();
    for (kind, count, label) in plan {
        let capacity = match kind {
            FacilityKind::Hospital => round_up(residents * 3 / 1_000 / count, 10),
            FacilityKind::School => round_up(residents * 12 / 100 / count, 50),
            _ => 4,
        };
        for zone in p_median(world, count as usize) {
            facilities.push(Facility {
                id: FacilityId::from_index(facilities.len()),
                name: places.with_suffix(label),
                kind,
                zone,
                capacity: Some(capacity),
            });
        }
    }
    for zone in world.zones.iter().filter(|z| z.land_use == LandUse::Park) {
        facilities.push(Facility {
            id: FacilityId::from_index(facilities.len()),
            name: places.with_suffix("Park"),
            kind: FacilityKind::Park,
            zone: zone.id,
            capacity: None,
        });
    }
    world.facilities = facilities;
}

// ---------------------------------------------------------------- transit

/// Orders points counter-clockwise around the origin, starting east, in integers.
fn angular_order(a: Point, b: Point) -> Ordering {
    let half = |p: Point| u8::from(!(p.y > 0 || (p.y == 0 && p.x > 0)));
    half(a).cmp(&half(b)).then_with(|| {
        let cross = i64::from(a.x) * i64::from(b.y) - i64::from(a.y) * i64::from(b.x);
        0.cmp(&cross)
    })
}

fn nearest_zone(world: &World, district: Option<DistrictId>, to: Point) -> Option<&Zone> {
    world
        .zones
        .iter()
        .filter(|z| district.is_none_or(|d| z.district == d))
        .min_by_key(|z| (z.centroid.distance_sq(to), z.id))
}

fn build_transit(world: &mut World, graph: &RoadGraph, p: &Params, seed: Seed) {
    let Some(core_zone) = nearest_zone(world, None, Point::ORIGIN) else {
        return;
    };
    let core = core_zone.access_node;

    // One terminal per outer district that has zones, in angular order.
    let mut outer: Vec<(DistrictId, NodeId, Point)> = world
        .districts
        .iter()
        .filter(|d| d.kind != DistrictKind::Centre)
        .filter_map(|d| {
            nearest_zone(world, Some(d.id), d.center).map(|z| (d.id, z.access_node, d.center))
        })
        .collect();
    outer.sort_by(|a, b| angular_order(a.2, b.2).then(a.0.cmp(&b.0)));
    let n = outer.len();

    // Candidate routes: through the centre, then radial leftovers, then orbitals.
    let mut routes: Vec<(usize, usize, bool)> = Vec::new();
    for k in 0..n / 2 {
        routes.push((k, k + n / 2, true));
    }
    if n % 2 == 1 {
        routes.push((n - 1, usize::MAX, true));
    }
    if n >= 3 {
        for k in 0..n {
            routes.push((k, (k + 1) % n, false));
        }
    }
    routes.truncate(p.trams + p.buses);

    let mut stop_names = NameGen::new(stream(seed, "names/stops"));
    let mut stop_at: BTreeMap<NodeId, StopId> = BTreeMap::new();
    let mut lines_at: BTreeMap<StopId, Vec<LineId>> = BTreeMap::new();
    let street_names: Vec<Vec<StreetId>> = {
        let mut by_node = vec![Vec::new(); world.nodes.len()];
        for road in &world.roads {
            for node in [road.a, road.b] {
                let list: &mut Vec<StreetId> = &mut by_node[node.index()];
                if !list.contains(&road.street) {
                    list.push(road.street);
                }
            }
        }
        for list in &mut by_node {
            list.sort_unstable();
        }
        by_node
    };

    let road_len: BTreeMap<(NodeId, NodeId), u32> = world
        .roads
        .iter()
        .flat_map(|r| [((r.a, r.b), r.length_m), ((r.b, r.a), r.length_m)])
        .collect();

    for (i, &(from, to, via_core)) in routes.iter().enumerate() {
        let start = outer[from].1;
        let end_node = if to == usize::MAX { core } else { outer[to].1 };
        let path = if via_core && to != usize::MAX {
            let mut first = graph.route(start, core).expect("network is connected");
            let second = graph.route(core, end_node).expect("network is connected");
            first.extend_from_slice(&second[1..]);
            first
        } else {
            graph.route(start, end_node).expect("network is connected")
        };
        if path.len() < 2 {
            continue;
        }

        let mode = if i < p.trams {
            TransitMode::Tram
        } else {
            TransitMode::Bus
        };
        let stop_spacing = match mode {
            TransitMode::Tram => 700,
            TransitMode::Bus => 500,
        };
        let line_id = LineId::from_index(world.lines.len());

        let mut stop_nodes = vec![path[0]];
        let mut since = 0u32;
        for pair in path.windows(2) {
            since += road_len[&(pair[0], pair[1])];
            let node = pair[1];
            let last = node == *path.last().expect("non-empty");
            if since >= stop_spacing || node == core || last {
                if stop_nodes.last() != Some(&node) {
                    stop_nodes.push(node);
                }
                since = 0;
            }
        }

        let mut stops = Vec::with_capacity(stop_nodes.len());
        for node in stop_nodes {
            let stop = *stop_at.entry(node).or_insert_with(|| {
                let id = StopId::from_index(world.stops.len());
                let label = street_names[node.index()]
                    .iter()
                    .take(2)
                    .map(|s| world.streets[s.index()].name.as_str())
                    .collect::<Vec<_>>()
                    .join(" / ");
                world.stops.push(TransitStop {
                    id,
                    name: stop_names.exact(label),
                    node,
                });
                id
            });
            if stops.last() != Some(&stop) {
                stops.push(stop);
            }
            let served = lines_at.entry(stop).or_default();
            if !served.contains(&line_id) {
                served.push(line_id);
            }
        }

        let district_name = |d: DistrictId| world.districts[d.index()].name.clone();
        let from_name = district_name(outer[from].0);
        let to_name = if to == usize::MAX {
            world.districts[0].name.clone()
        } else {
            district_name(outer[to].0)
        };
        let (name, headway_s, vehicle_capacity) = match mode {
            TransitMode::Tram => (
                format!("Tram T{}: {from_name} – {to_name}", i + 1),
                360,
                220,
            ),
            TransitMode::Bus => (
                format!("Bus {}: {from_name} – {to_name}", i + 1 - p.trams),
                600,
                85,
            ),
        };
        world.lines.push(TransitLine {
            id: line_id,
            name,
            mode,
            path,
            stops,
            headway_s,
            vehicle_capacity,
        });
    }

    // Interchanges: stops served by three or more lines, plus the centre's
    // stop if two or more lines meet there.
    let core_stop = stop_at.get(&core).copied();
    let mut hub_names = NameGen::new(stream(seed, "names/hubs"));
    for (&stop, served) in &lines_at {
        let is_core = Some(stop) == core_stop;
        if served.len() >= 3 || (is_core && served.len() >= 2) {
            let name = if is_core {
                "Central Interchange".to_owned()
            } else {
                let at = world.nodes[world.stops[stop.index()].node.index()].pos;
                let zone = nearest_zone(world, None, at).expect("zones exist");
                format!(
                    "{} Interchange",
                    world.districts[zone.district.index()].name
                )
            };
            let limit = 2_000 * u32::try_from(served.len()).expect("few lines");
            world.hubs.push(Hub {
                id: HubId::from_index(world.hubs.len()),
                name: hub_names.exact(name),
                stops: vec![stop],
                passenger_limit: limit,
            });
        }
    }
}

// ---------------------------------------------------------------- bounds

fn bounds(world: &World) -> Bounds {
    let points = world
        .nodes
        .iter()
        .map(|n| n.pos)
        .chain(world.zones.iter().flat_map(|z| z.outline.iter().copied()))
        .chain(world.districts.iter().map(|d| d.center));
    let mut b = Bounds {
        min: Point::new(i32::MAX, i32::MAX),
        max: Point::new(i32::MIN, i32::MIN),
    };
    for p in points {
        b.min.x = b.min.x.min(p.x);
        b.min.y = b.min.y.min(p.y);
        b.max.x = b.max.x.max(p.x);
        b.max.y = b.max.y.max(p.y);
    }
    b
}
