//! Runs checked rules against a world and its derived state.
//!
//! Pass or fail is decided exactly: travel times are compared as integer
//! deciseconds and shares with integer arithmetic, so the set of violations
//! is identical however the derived state was produced (docs/PLAN.md S1).

use cp_sim::DerivedState;
use cp_sim::access::AccessTable;
use cp_world::World;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ast::BinOp;
use crate::ir::{
    Attr, Const, EntityKind, EnumVal, Predicate, Quantifier, Quantity, Rule, Subject, TExpr,
};

/// Something in the world, by kind and id.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
pub struct EntityRef {
    pub kind: EntityKind,
    pub id: u32,
}

/// One thing that breaks a rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Failure {
    pub entity: EntityRef,
    /// The measured value (see the report's `observed_label`), if the rule has one.
    /// For `reach`, null when no facility can be reached at all.
    pub observed: Option<f64>,
    /// What it was compared with.
    pub limit: Option<f64>,
}

/// For `at least N% of` rules: how much of the whole meets the rule.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Share {
    pub required_percent: f64,
    /// Entities, residents or jobs that meet the rule.
    pub met: u64,
    pub total: u64,
}

/// The outcome of one rule.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RuleReport {
    pub name: String,
    pub title: Option<String>,
    /// Soft rules add a penalty instead of having to hold.
    pub soft: bool,
    pub weight: f64,
    pub quantifier: Quantifier,
    pub subject: Subject,
    pub passed: bool,
    /// Entities the rule looked at (after its `where` condition).
    pub checked: u32,
    /// What breaks the rule, by entity id. For `at least` rules, the entities
    /// that do not meet it, whether or not the share as a whole is met.
    pub failing: Vec<Failure>,
    pub share: Option<Share>,
    pub observed_label: Option<String>,
    pub limit_label: Option<String>,
    pub unit: Option<String>,
    /// The derived quantities the rule reads.
    pub reads: Vec<Quantity>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Value<'a> {
    Num(f64),
    /// Deciseconds.
    Dur(f64),
    Bool(bool),
    Text(&'a str),
    Enum(EnumVal),
}

impl Value<'_> {
    fn num(self) -> f64 {
        match self {
            Self::Num(v) | Self::Dur(v) => v,
            Self::Bool(_) | Self::Text(_) | Self::Enum(_) => f64::NAN,
        }
    }

    /// For display: numbers as they are, times in minutes.
    fn shown(self) -> Option<f64> {
        match self {
            Self::Num(v) => Some(v),
            Self::Dur(ds) => Some(ds / 600.0),
            _ => None,
        }
    }
}

struct Ctx<'a> {
    world: &'a World,
    derived: &'a DerivedState,
}

impl<'a> Ctx<'a> {
    fn count(&self, kind: EntityKind) -> usize {
        match kind {
            EntityKind::Zone => self.world.zones.len(),
            EntityKind::Road => self.world.roads.len(),
            EntityKind::Hub => self.world.hubs.len(),
            EntityKind::Line => self.world.lines.len(),
            EntityKind::Stop => self.world.stops.len(),
            EntityKind::Facility => self.world.facilities.len(),
        }
    }

    fn attr(&self, attr: Attr, i: usize) -> Value<'a> {
        let w = self.world;
        let d = self.derived;
        let n = |v: u32| Value::Num(f64::from(v));
        match attr {
            Attr::ZoneUse => Value::Enum(EnumVal::LandUse(w.zones[i].land_use)),
            Attr::ZoneResidents => n(w.zones[i].residents),
            Attr::ZoneJobs => n(w.zones[i].jobs),
            Attr::ZoneDistrict => Value::Text(&w.districts[w.zones[i].district.index()].name),
            Attr::ZoneName => Value::Text(&w.zones[i].name),
            Attr::RoadClass => Value::Enum(EnumVal::RoadClass(w.roads[i].class)),
            Attr::RoadLanes => n(u32::from(w.roads[i].lanes)),
            Attr::RoadSpeed => n(u32::from(w.roads[i].speed_kmh)),
            Attr::RoadCapacity => n(w.roads[i].capacity_vph),
            Attr::RoadLength => n(w.roads[i].length_m),
            Attr::RoadPeakLoad => Value::Num(d.roads[i].flow_ab.max(d.roads[i].flow_ba)),
            Attr::RoadStreet => Value::Text(&w.streets[w.roads[i].street.index()].name),
            Attr::HubPeakPassengers => Value::Num(d.hubs[i].passengers),
            Attr::HubLimit => n(w.hubs[i].passenger_limit),
            Attr::HubName => Value::Text(&w.hubs[i].name),
            Attr::LineMode => Value::Enum(EnumVal::TransitMode(w.lines[i].mode)),
            Attr::LineHeadway => Value::Dur(f64::from(w.lines[i].headway_s) * 10.0),
            Attr::LineCapacity => Value::Num(d.lines[i].capacity_pph),
            Attr::LinePeakLoad => Value::Num(d.lines[i].peak_load),
            Attr::LineStops => n(u32::try_from(w.lines[i].stops.len()).unwrap_or(u32::MAX)),
            Attr::LineName => Value::Text(&w.lines[i].name),
            Attr::StopBoardings => Value::Num(d.stops[i].boardings),
            Attr::StopAlightings => Value::Num(d.stops[i].alightings),
            Attr::StopName => Value::Text(&w.stops[i].name),
            Attr::FacilityKind => Value::Enum(EnumVal::FacilityKind(w.facilities[i].kind)),
            Attr::FacilityCapacity => n(w.facilities[i].capacity.unwrap_or(0)),
            Attr::FacilityName => Value::Text(&w.facilities[i].name),
        }
    }

    fn eval(&self, expr: &'a TExpr, i: usize) -> Value<'a> {
        match expr {
            TExpr::Const(c) => match c {
                Const::Number(v) => Value::Num(*v),
                Const::Duration(ds) => Value::Dur(*ds),
                Const::Bool(b) => Value::Bool(*b),
                Const::Text(t) => Value::Text(t),
                Const::Enum(e) => Value::Enum(*e),
            },
            TExpr::Attr(a) => self.attr(*a, i),
            TExpr::Neg(e) => match self.eval(e, i) {
                Value::Dur(v) => Value::Dur(-v),
                v => Value::Num(-v.num()),
            },
            TExpr::Not(e) => Value::Bool(!matches!(self.eval(e, i), Value::Bool(true))),
            TExpr::Binary { op, left, right } => {
                // `and`/`or` short-circuit, so later operands are not needed.
                if *op == BinOp::And {
                    return Value::Bool(self.truth(left, i) && self.truth(right, i));
                }
                if *op == BinOp::Or {
                    return Value::Bool(self.truth(left, i) || self.truth(right, i));
                }
                let (l, r) = (self.eval(left, i), self.eval(right, i));
                let dur = matches!(l, Value::Dur(_)) || matches!(r, Value::Dur(_));
                let arith = |v: f64| if dur { Value::Dur(v) } else { Value::Num(v) };
                match op {
                    BinOp::Add => arith(l.num() + r.num()),
                    BinOp::Sub => arith(l.num() - r.num()),
                    BinOp::Mul => arith(l.num() * r.num()),
                    BinOp::Div => {
                        // time / time is a plain ratio.
                        let both = matches!((l, r), (Value::Dur(_), Value::Dur(_)));
                        let v = l.num() / r.num();
                        if both { Value::Num(v) } else { arith(v) }
                    }
                    BinOp::Eq => Value::Bool(l == r),
                    BinOp::Ne => Value::Bool(l != r),
                    BinOp::Lt => Value::Bool(l.num() < r.num()),
                    BinOp::Le => Value::Bool(l.num() <= r.num()),
                    BinOp::Gt => Value::Bool(l.num() > r.num()),
                    BinOp::Ge => Value::Bool(l.num() >= r.num()),
                    BinOp::And | BinOp::Or => unreachable!("handled above"),
                }
            }
        }
    }

    fn truth(&self, expr: &'a TExpr, i: usize) -> bool {
        matches!(self.eval(expr, i), Value::Bool(true))
    }

    fn table(
        &self,
        facility: cp_world::FacilityKind,
        mode: cp_sim::Mode,
    ) -> Option<&'a AccessTable> {
        self.derived
            .accessibility
            .iter()
            .find(|t| t.kind == facility && t.mode == mode)
    }
}

// One index runs through several parallel tables (world entities, derived
// loads, access times), so a range loop is the clearest form.
#[allow(clippy::needless_range_loop)]
pub fn evaluate(rule: &Rule, world: &World, derived: &DerivedState) -> RuleReport {
    let ctx = Ctx { world, derived };
    let kind = rule.subject.entity();
    let tables: Vec<&AccessTable> = match &rule.predicate {
        Predicate::Reach {
            facility, modes, ..
        } => modes
            .iter()
            .filter_map(|&m| ctx.table(*facility, m))
            .collect(),
        Predicate::Have { .. } => Vec::new(),
    };

    let mut checked = 0u32;
    let mut failing = Vec::new();
    let (mut met, mut total) = (0u64, 0u64);
    for i in 0..ctx.count(kind) {
        if let Some(filter) = &rule.filter
            && !ctx.truth(filter, i)
        {
            continue;
        }
        let weight = match rule.subject {
            Subject::Residents => u64::from(world.zones[i].residents),
            Subject::Jobs => u64::from(world.zones[i].jobs),
            _ => 1,
        };
        if weight == 0 {
            continue;
        }
        checked += 1;
        total += weight;

        let (holds, observed, limit) = match &rule.predicate {
            Predicate::Reach { limit_ds, .. } => {
                let best = tables
                    .iter()
                    .filter_map(|t| t.times.get(i))
                    .filter(|t| t.is_reachable())
                    .map(|t| t.deciseconds())
                    .min();
                let holds = best.is_some_and(|b| b <= *limit_ds);
                (
                    holds,
                    best.map(|b| f64::from(b) / 600.0),
                    Some(f64::from(*limit_ds) / 600.0),
                )
            }
            Predicate::Have { expr, sides } => {
                let holds = ctx.truth(expr, i);
                let (o, l) = sides.as_ref().map_or((None, None), |(l, r)| {
                    (ctx.eval(l, i).shown(), ctx.eval(r, i).shown())
                });
                (holds, o, l)
            }
        };
        // `no … may P` fails where P holds; the others fail where it does not.
        let fails = if rule.quantifier == Quantifier::No {
            holds
        } else {
            !holds
        };
        if fails {
            failing.push(Failure {
                entity: EntityRef {
                    kind,
                    id: u32::try_from(i).unwrap_or(u32::MAX),
                },
                observed,
                limit,
            });
        } else {
            met += weight;
        }
    }

    let (passed, share) = match rule.quantifier {
        Quantifier::AtLeast { tenths } => (
            u128::from(met) * 1000 >= u128::from(tenths) * u128::from(total),
            Some(Share {
                required_percent: f64::from(tenths) / 10.0,
                met,
                total,
            }),
        ),
        Quantifier::Every | Quantifier::No => (failing.is_empty(), None),
    };

    RuleReport {
        name: rule.name.clone(),
        title: rule.title.clone(),
        soft: rule.soft,
        weight: rule.weight,
        quantifier: rule.quantifier,
        subject: rule.subject,
        passed,
        checked,
        failing,
        share,
        observed_label: rule.observed_label.clone(),
        limit_label: rule.limit_label.clone(),
        unit: rule.unit.clone(),
        reads: rule.reads.clone(),
    }
}
