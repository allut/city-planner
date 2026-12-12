//! The checked form of a rule: names resolved, types known, and the derived
//! quantities it reads declared (what Phase 8 uses to re-evaluate only the
//! rules a change can affect).

use cp_sim::Mode;
use cp_world::{FacilityKind, LandUse, RoadClass, TransitMode};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ast::BinOp;

/// A kind of thing in the world that a rule can be about.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum EntityKind {
    Zone,
    Road,
    Hub,
    Line,
    Stop,
    Facility,
}

/// What a rule quantifies over. `residents` and `jobs` are zones, each
/// counted by its residents or jobs (only with `at least N% of`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Subject {
    Zones,
    Roads,
    Hubs,
    Lines,
    Stops,
    Facilities,
    Residents,
    Jobs,
}

impl Subject {
    pub const fn entity(self) -> EntityKind {
        match self {
            Self::Zones | Self::Residents | Self::Jobs => EntityKind::Zone,
            Self::Roads => EntityKind::Road,
            Self::Hubs => EntityKind::Hub,
            Self::Lines => EntityKind::Line,
            Self::Stops => EntityKind::Stop,
            Self::Facilities => EntityKind::Facility,
        }
    }

    pub const fn is_weighted(self) -> bool {
        matches!(self, Self::Residents | Self::Jobs)
    }

    /// Singular and plural spellings.
    pub const WORDS: [(&'static str, Self); 15] = [
        ("zone", Self::Zones),
        ("zones", Self::Zones),
        ("road", Self::Roads),
        ("roads", Self::Roads),
        ("hub", Self::Hubs),
        ("hubs", Self::Hubs),
        ("line", Self::Lines),
        ("lines", Self::Lines),
        ("stop", Self::Stops),
        ("stops", Self::Stops),
        ("facility", Self::Facilities),
        ("facilities", Self::Facilities),
        ("residents", Self::Residents),
        ("jobs", Self::Jobs),
        ("resident", Self::Residents),
    ];
}

/// A derived quantity a rule reads. The world's own attributes are `world`.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Quantity {
    World,
    /// Times to the nearest facility of `facility` by `mode`.
    Access {
        facility: FacilityKind,
        mode: Mode,
    },
    RoadLoads,
    LineLoads,
    StopLoads,
    HubLoads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    Number,
    /// A time; held in deciseconds.
    Duration,
    Bool,
    Text,
    LandUse,
    RoadClass,
    TransitMode,
    FacilityKind,
}

impl Ty {
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Number => "a number",
            Self::Duration => "a time",
            Self::Bool => "true or false",
            Self::Text => "a name",
            Self::LandUse => "a land use",
            Self::RoadClass => "a road class",
            Self::TransitMode => "a transit mode",
            Self::FacilityKind => "a facility kind",
        }
    }

    pub const fn is_ordered(self) -> bool {
        matches!(self, Self::Number | Self::Duration)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Attr {
    ZoneUse,
    ZoneResidents,
    ZoneJobs,
    ZoneDistrict,
    ZoneName,
    RoadClass,
    RoadLanes,
    RoadSpeed,
    RoadCapacity,
    RoadLength,
    RoadPeakLoad,
    RoadStreet,
    HubPeakPassengers,
    HubLimit,
    HubName,
    LineMode,
    LineHeadway,
    LineCapacity,
    LinePeakLoad,
    LineStops,
    LineName,
    StopBoardings,
    StopAlightings,
    StopName,
    FacilityKind,
    FacilityCapacity,
    FacilityName,
}

#[derive(Debug)]
pub struct AttrInfo {
    pub word: &'static str,
    pub attr: Attr,
    pub ty: Ty,
    pub reads: Quantity,
    /// Shown in the language reference and in hover help.
    pub meaning: &'static str,
}

const fn info(
    word: &'static str,
    attr: Attr,
    ty: Ty,
    reads: Quantity,
    meaning: &'static str,
) -> AttrInfo {
    AttrInfo {
        word,
        attr,
        ty,
        reads,
        meaning,
    }
}

use Quantity::{HubLoads, LineLoads, RoadLoads, StopLoads, World as W};

pub const ZONE_ATTRS: &[AttrInfo] = &[
    info(
        "use",
        Attr::ZoneUse,
        Ty::LandUse,
        W,
        "land use: residential, commercial, industrial or park",
    ),
    info(
        "residents",
        Attr::ZoneResidents,
        Ty::Number,
        W,
        "people living in the zone",
    ),
    info("jobs", Attr::ZoneJobs, Ty::Number, W, "jobs in the zone"),
    info(
        "district",
        Attr::ZoneDistrict,
        Ty::Text,
        W,
        "name of the zone's district",
    ),
    info("name", Attr::ZoneName, Ty::Text, W, "the zone's name"),
];

pub const ROAD_ATTRS: &[AttrInfo] = &[
    info(
        "class",
        Attr::RoadClass,
        Ty::RoadClass,
        W,
        "arterial, collector or local",
    ),
    info(
        "lanes",
        Attr::RoadLanes,
        Ty::Number,
        W,
        "lanes in each direction",
    ),
    info("speed", Attr::RoadSpeed, Ty::Number, W, "speed limit, km/h"),
    info(
        "capacity",
        Attr::RoadCapacity,
        Ty::Number,
        W,
        "vehicles per hour each way",
    ),
    info(
        "length",
        Attr::RoadLength,
        Ty::Number,
        W,
        "length in metres",
    ),
    info(
        "peak_load",
        Attr::RoadPeakLoad,
        Ty::Number,
        RoadLoads,
        "vehicles per hour in the peak, busier direction",
    ),
    info(
        "street",
        Attr::RoadStreet,
        Ty::Text,
        W,
        "name of the street",
    ),
];

pub const HUB_ATTRS: &[AttrInfo] = &[
    info(
        "peak_passengers",
        Attr::HubPeakPassengers,
        Ty::Number,
        HubLoads,
        "boardings plus alightings per peak hour",
    ),
    info(
        "limit",
        Attr::HubLimit,
        Ty::Number,
        W,
        "passengers per hour the interchange is built for",
    ),
    info("name", Attr::HubName, Ty::Text, W, "the interchange's name"),
];

pub const LINE_ATTRS: &[AttrInfo] = &[
    info("mode", Attr::LineMode, Ty::TransitMode, W, "bus or tram"),
    info(
        "headway",
        Attr::LineHeadway,
        Ty::Duration,
        W,
        "time between vehicles",
    ),
    info(
        "capacity",
        Attr::LineCapacity,
        Ty::Number,
        W,
        "riders per hour the line can carry",
    ),
    info(
        "peak_load",
        Attr::LinePeakLoad,
        Ty::Number,
        LineLoads,
        "riders per hour on the busiest stretch",
    ),
    info("stops", Attr::LineStops, Ty::Number, W, "number of stops"),
    info("name", Attr::LineName, Ty::Text, W, "the line's name"),
];

pub const STOP_ATTRS: &[AttrInfo] = &[
    info(
        "boardings",
        Attr::StopBoardings,
        Ty::Number,
        StopLoads,
        "riders boarding per peak hour",
    ),
    info(
        "alightings",
        Attr::StopAlightings,
        Ty::Number,
        StopLoads,
        "riders leaving per peak hour",
    ),
    info("name", Attr::StopName, Ty::Text, W, "the stop's name"),
];

pub const FACILITY_ATTRS: &[AttrInfo] = &[
    info(
        "kind",
        Attr::FacilityKind,
        Ty::FacilityKind,
        W,
        "hospital, school, fire_station or park",
    ),
    info(
        "capacity",
        Attr::FacilityCapacity,
        Ty::Number,
        W,
        "beds, pupils or crews (0 for parks)",
    ),
    info(
        "name",
        Attr::FacilityName,
        Ty::Text,
        W,
        "the facility's name",
    ),
];

pub const fn attributes(entity: EntityKind) -> &'static [AttrInfo] {
    match entity {
        EntityKind::Zone => ZONE_ATTRS,
        EntityKind::Road => ROAD_ATTRS,
        EntityKind::Hub => HUB_ATTRS,
        EntityKind::Line => LINE_ATTRS,
        EntityKind::Stop => STOP_ATTRS,
        EntityKind::Facility => FACILITY_ATTRS,
    }
}

/// An enum value written in a rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnumVal {
    LandUse(LandUse),
    RoadClass(RoadClass),
    TransitMode(TransitMode),
    FacilityKind(FacilityKind),
}

impl EnumVal {
    pub const fn ty(self) -> Ty {
        match self {
            Self::LandUse(_) => Ty::LandUse,
            Self::RoadClass(_) => Ty::RoadClass,
            Self::TransitMode(_) => Ty::TransitMode,
            Self::FacilityKind(_) => Ty::FacilityKind,
        }
    }

    pub const ALL: [(&'static str, Self); 13] = [
        ("residential", Self::LandUse(LandUse::Residential)),
        ("commercial", Self::LandUse(LandUse::Commercial)),
        ("industrial", Self::LandUse(LandUse::Industrial)),
        ("park", Self::LandUse(LandUse::Park)),
        ("arterial", Self::RoadClass(RoadClass::Arterial)),
        ("collector", Self::RoadClass(RoadClass::Collector)),
        ("local", Self::RoadClass(RoadClass::Local)),
        ("bus", Self::TransitMode(TransitMode::Bus)),
        ("tram", Self::TransitMode(TransitMode::Tram)),
        ("hospital", Self::FacilityKind(FacilityKind::Hospital)),
        ("school", Self::FacilityKind(FacilityKind::School)),
        (
            "fire_station",
            Self::FacilityKind(FacilityKind::FireStation),
        ),
        ("park", Self::FacilityKind(FacilityKind::Park)),
    ];
}

pub const FACILITY_WORDS: [(&str, FacilityKind); 4] = [
    ("hospital", FacilityKind::Hospital),
    ("school", FacilityKind::School),
    ("fire_station", FacilityKind::FireStation),
    ("park", FacilityKind::Park),
];

pub const MODE_WORDS: [(&str, Mode); 3] = [
    ("walk", Mode::Walk),
    ("car", Mode::Car),
    ("transit", Mode::Transit),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Const {
    Number(f64),
    /// Deciseconds.
    Duration(f64),
    Bool(bool),
    Text(String),
    Enum(EnumVal),
}

/// A type-checked expression.
#[derive(Debug, Clone, PartialEq)]
pub enum TExpr {
    Const(Const),
    Attr(Attr),
    Neg(Box<TExpr>),
    Not(Box<TExpr>),
    Binary {
        op: BinOp,
        left: Box<TExpr>,
        right: Box<TExpr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Quantifier {
    /// Every entity must satisfy the predicate.
    Every,
    /// No entity may satisfy the predicate.
    No,
    /// At least this share must satisfy it, in tenths of a percent (955 = 95.5%).
    AtLeast { tenths: u32 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Predicate {
    Reach {
        facility: FacilityKind,
        modes: Vec<Mode>,
        limit_ds: u32,
    },
    Have {
        expr: TExpr,
        /// When the predicate is a comparison of numbers or times, its two
        /// sides, evaluated separately to show the observed value and limit.
        sides: Option<(TExpr, TExpr)>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Rule {
    pub name: String,
    pub title: Option<String>,
    pub soft: bool,
    /// Penalty weight for soft rules; 1 for hard rules.
    pub weight: f64,
    pub quantifier: Quantifier,
    pub subject: Subject,
    pub filter: Option<TExpr>,
    pub predicate: Predicate,
    /// Sorted, without repeats.
    pub reads: Vec<Quantity>,
    /// What a failure's observed value measures, e.g. "peak_load".
    pub observed_label: Option<String>,
    /// What it is compared with, e.g. "0.9 * capacity".
    pub limit_label: Option<String>,
    /// Unit of observed values and limits ("min" for times), if any.
    pub unit: Option<String>,
}
