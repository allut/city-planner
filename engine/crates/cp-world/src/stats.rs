//! Summary figures for a world, computed once in the engine so every client
//! shows the same numbers.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::{FacilityKind, LandUse, RoadClass, TransitMode, World};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorldStats {
    pub residents: u64,
    pub jobs: u64,
    pub districts: u32,
    pub zones: u32,
    pub residential_zones: u32,
    pub commercial_zones: u32,
    pub industrial_zones: u32,
    pub park_zones: u32,
    pub road_nodes: u32,
    pub road_segments: u32,
    pub arterial_km: u32,
    pub collector_km: u32,
    pub local_km: u32,
    pub hospitals: u32,
    pub schools: u32,
    pub fire_stations: u32,
    pub parks: u32,
    pub tram_lines: u32,
    pub bus_lines: u32,
    pub stops: u32,
    pub hubs: u32,
}

fn count<T>(items: &[T], pred: impl Fn(&T) -> bool) -> u32 {
    u32::try_from(items.iter().filter(|i| pred(i)).count()).expect("counts fit in u32")
}

fn len<T>(items: &[T]) -> u32 {
    u32::try_from(items.len()).expect("counts fit in u32")
}

impl WorldStats {
    pub fn of(world: &World) -> Self {
        let km = |class: RoadClass| {
            let m: u64 = world
                .roads
                .iter()
                .filter(|r| r.class == class)
                .map(|r| u64::from(r.length_m))
                .sum();
            u32::try_from(m / 1_000).expect("road km fit in u32")
        };
        let zones = |u: LandUse| count(&world.zones, |z| z.land_use == u);
        let facilities = |k: FacilityKind| count(&world.facilities, |f| f.kind == k);
        let lines = |m: TransitMode| count(&world.lines, |l| l.mode == m);
        Self {
            residents: world.zones.iter().map(|z| u64::from(z.residents)).sum(),
            jobs: world.zones.iter().map(|z| u64::from(z.jobs)).sum(),
            districts: len(&world.districts),
            zones: len(&world.zones),
            residential_zones: zones(LandUse::Residential),
            commercial_zones: zones(LandUse::Commercial),
            industrial_zones: zones(LandUse::Industrial),
            park_zones: zones(LandUse::Park),
            road_nodes: len(&world.nodes),
            road_segments: len(&world.roads),
            arterial_km: km(RoadClass::Arterial),
            collector_km: km(RoadClass::Collector),
            local_km: km(RoadClass::Local),
            hospitals: facilities(FacilityKind::Hospital),
            schools: facilities(FacilityKind::School),
            fire_stations: facilities(FacilityKind::FireStation),
            parks: facilities(FacilityKind::Park),
            tram_lines: lines(TransitMode::Tram),
            bus_lines: lines(TransitMode::Bus),
            stops: len(&world.stops),
            hubs: len(&world.hubs),
        }
    }
}
