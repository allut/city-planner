//! The city model.
//!
//! Coordinates are whole metres on an abstract plane: x grows east, y grows
//! north, and (0, 0) is the city centre. There is no latitude or longitude,
//! so a world cannot be laid onto a real map (docs/PLAN.md S3).
//!
//! Every collection is a `Vec` whose index is the entity's id, so iteration
//! order is the id order everywhere.

use cp_core::{Seed, TravelTime, define_id};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

define_id!(
    /// A district: a named part of the city.
    DistrictId
);
define_id!(
    /// A road intersection or bend.
    NodeId
);
define_id!(
    /// A two-way road segment between two nodes.
    RoadId
);
define_id!(
    /// A named street: a run of road segments.
    StreetId
);
define_id!(
    /// A zone: a block of land with one land use.
    ZoneId
);
define_id!(
    /// A hospital, school, fire station or park.
    FacilityId
);
define_id!(
    /// A transit stop at a road node.
    StopId
);
define_id!(
    /// A transit line.
    LineId
);
define_id!(
    /// An interchange: a stop where several lines meet.
    HubId
);

/// A point in metres. x grows east, y grows north.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    pub const ORIGIN: Self = Self { x: 0, y: 0 };

    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// Squared distance in m², exact.
    pub fn distance_sq(self, other: Self) -> u64 {
        let dx = i64::from(self.x) - i64::from(other.x);
        let dy = i64::from(self.y) - i64::from(other.y);
        (dx * dx + dy * dy).unsigned_abs()
    }

    /// Distance in metres, rounded down. Integer-only, so identical everywhere.
    pub fn distance(self, other: Self) -> u32 {
        u32::try_from(self.distance_sq(other).isqrt()).expect("distances fit in u32")
    }
}

/// Which generator settings a world was made with: `small` has about 6,000
/// residents and is fast (most tests use it); `reference` has 50,000 residents
/// and about 1,700 road segments, and is the performance reference.
// Variant docs live here: per-variant docs turn the JSON Schema enum into a
// `oneOf`, which the Python and TypeScript generators render poorly.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum WorldSize {
    Small,
    Reference,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WorldMeta {
    /// Always "Nimbrook": the one fictional city this project models.
    pub city: String,
    pub seed: Seed,
    pub size: WorldSize,
    /// Bumped whenever the generator's output changes for an existing seed.
    pub generator_version: u32,
    /// Always true: nothing in a world describes a real place or person.
    pub synthetic: bool,
    /// The axis-aligned bounds of everything in the world.
    pub bounds: Bounds,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Bounds {
    pub min: Point,
    pub max: Point,
}

/// `centre` is the commercial, dense city centre; there is exactly one.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum DistrictKind {
    Centre,
    Residential,
    Industrial,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct District {
    pub id: DistrictId,
    pub name: String,
    pub kind: DistrictKind,
    pub center: Point,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RoadNode {
    pub id: NodeId,
    pub pos: Point,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum RoadClass {
    Arterial,
    Collector,
    Local,
}

impl RoadClass {
    /// Lanes in each direction.
    pub const fn lanes(self) -> u8 {
        match self {
            Self::Arterial => 2,
            Self::Collector | Self::Local => 1,
        }
    }

    pub const fn speed_kmh(self) -> u16 {
        match self {
            Self::Arterial => 50,
            Self::Collector => 40,
            Self::Local => 30,
        }
    }

    /// Vehicles per hour per lane at capacity.
    pub const fn lane_capacity_vph(self) -> u32 {
        match self {
            Self::Arterial => 1_800,
            Self::Collector => 1_000,
            Self::Local => 600,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RoadSegment {
    pub id: RoadId,
    pub street: StreetId,
    /// The lower node id; segments are two-way.
    pub a: NodeId,
    pub b: NodeId,
    pub class: RoadClass,
    pub length_m: u32,
    /// Lanes in each direction.
    pub lanes: u8,
    pub speed_kmh: u16,
    /// Vehicles per hour in each direction at capacity.
    pub capacity_vph: u32,
}

impl RoadSegment {
    /// Time to drive the segment with no traffic, rounded up.
    pub fn free_flow_time(&self) -> TravelTime {
        // t[ds] = 36 * length[m] / speed[km/h]
        let ds = (u64::from(self.length_m) * 36).div_ceil(u64::from(self.speed_kmh));
        TravelTime::from_deciseconds(u32::try_from(ds).unwrap_or(u32::MAX - 1))
    }

    /// The node at the other end from `node`.
    pub fn other(&self, node: NodeId) -> NodeId {
        if node == self.a { self.b } else { self.a }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Street {
    pub id: StreetId,
    pub name: String,
    pub class: RoadClass,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum LandUse {
    Residential,
    Commercial,
    Industrial,
    Park,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Zone {
    pub id: ZoneId,
    pub name: String,
    pub district: DistrictId,
    pub land_use: LandUse,
    /// The road node trips to and from this zone start and end at.
    pub access_node: NodeId,
    pub centroid: Point,
    /// Corners, counter-clockwise.
    pub outline: Vec<Point>,
    pub residents: u32,
    pub jobs: u32,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum FacilityKind {
    Hospital,
    School,
    FireStation,
    Park,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Facility {
    pub id: FacilityId,
    pub name: String,
    pub kind: FacilityKind,
    pub zone: ZoneId,
    /// Beds for a hospital, pupils for a school, crews for a fire station; none for a park.
    pub capacity: Option<u32>,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum TransitMode {
    Bus,
    Tram,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TransitStop {
    pub id: StopId,
    pub name: String,
    pub node: NodeId,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct TransitLine {
    pub id: LineId,
    pub name: String,
    pub mode: TransitMode,
    /// Every road node the line passes, in order.
    pub path: Vec<NodeId>,
    /// The stops served, in path order.
    pub stops: Vec<StopId>,
    /// Seconds between departures.
    pub headway_s: u32,
    /// Passengers per vehicle.
    pub vehicle_capacity: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Hub {
    pub id: HubId,
    pub name: String,
    pub stops: Vec<StopId>,
    /// Peak-hour boardings plus transfers the hub can handle.
    pub passenger_limit: u32,
}

/// A whole city.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct World {
    pub meta: WorldMeta,
    pub districts: Vec<District>,
    pub nodes: Vec<RoadNode>,
    pub streets: Vec<Street>,
    pub roads: Vec<RoadSegment>,
    pub zones: Vec<Zone>,
    pub facilities: Vec<Facility>,
    pub stops: Vec<TransitStop>,
    pub lines: Vec<TransitLine>,
    pub hubs: Vec<Hub>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integer_distance() {
        assert_eq!(Point::new(0, 0).distance(Point::new(3, 4)), 5);
        assert_eq!(Point::new(-3, 0).distance(Point::new(0, 4)), 5);
        assert_eq!(Point::new(0, 0).distance(Point::new(1, 1)), 1);
    }

    #[test]
    fn free_flow_time_rounds_up() {
        let road = RoadSegment {
            id: RoadId(0),
            street: StreetId(0),
            a: NodeId(0),
            b: NodeId(1),
            class: RoadClass::Arterial,
            length_m: 300,
            lanes: 2,
            speed_kmh: 50,
            capacity_vph: 3_600,
        };
        // 300 m at 50 km/h = 21.6 s -> 216 ds exactly.
        assert_eq!(road.free_flow_time().deciseconds(), 216);
        let road = RoadSegment {
            length_m: 301,
            ..road
        };
        // 21.672 s -> rounded up to 21.7 s.
        assert_eq!(road.free_flow_time().deciseconds(), 217);
    }

    #[test]
    fn enums_serialize_in_snake_case() {
        assert_eq!(
            serde_json::to_string(&FacilityKind::FireStation).unwrap(),
            "\"fire_station\""
        );
        assert_eq!(
            serde_json::to_string(&WorldSize::Reference).unwrap(),
            "\"reference\""
        );
    }
}
