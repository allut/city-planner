//! Rules against generated worlds, cross-checked by computing the same
//! answers directly from the derived state; determinism; and a fuzz test
//! that runs everywhere (the cargo-fuzz target runs longer in CI).

use cp_core::{Seed, SeedRng};
use cp_sim::{DerivedState, SimParams, compute};
use cp_world::{FacilityKind, LandUse, WorldSize};
use cp_worldgen::{GeneratedWorld, WorldConfig};

use crate::{DEFAULT_RULES, EntityKind, RuleCheck, check, compile};

fn world(seed: u64, size: WorldSize) -> (GeneratedWorld, DerivedState) {
    let generated = GeneratedWorld::new(WorldConfig {
        seed: Seed::new(seed).unwrap(),
        size,
    });
    let derived = compute(&generated.world, &SimParams::default());
    (generated, derived)
}

fn run(source: &str, seed: u64) -> (GeneratedWorld, DerivedState, RuleCheck) {
    let (g, d) = world(seed, WorldSize::Small);
    let result = check(source, &g.world, g.fingerprint, &d);
    (g, d, result)
}

#[test]
fn the_default_pack_compiles_cleanly() {
    let (rules, diagnostics) = compile(DEFAULT_RULES);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    assert_eq!(rules.len(), 7);
}

#[test]
fn road_load_matches_the_assignment() {
    let (g, d, result) = run(
        "rule r every road must have peak_load <= 0.05 * capacity",
        3,
    );
    let expected: Vec<u32> = g
        .world
        .roads
        .iter()
        .filter(|r| {
            let load = &d.roads[r.id.index()];
            load.flow_ab.max(load.flow_ba) > 0.05 * f64::from(r.capacity_vph)
        })
        .map(|r| r.id.0)
        .collect();
    let report = &result.reports[0];
    let got: Vec<u32> = report.failing.iter().map(|f| f.entity.id).collect();
    assert!(!expected.is_empty(), "pick a threshold some roads break");
    assert_eq!(got, expected);
    assert!(!report.passed);
    assert_eq!(report.checked as usize, g.world.roads.len());
    assert!(
        report
            .failing
            .iter()
            .all(|f| f.entity.kind == EntityKind::Road)
    );
    assert!(
        report
            .failing
            .iter()
            .all(|f| f.observed.unwrap() > f.limit.unwrap())
    );
}

#[test]
fn reach_uses_the_best_listed_mode_exactly() {
    let (g, d, result) = run(
        "rule r every zone where use = residential must reach hospital within 6 min by walk or transit",
        5,
    );
    let table = |mode| {
        d.accessibility
            .iter()
            .find(|t| t.kind == FacilityKind::Hospital && t.mode == mode)
            .unwrap()
    };
    let (walk, transit) = (table(cp_sim::Mode::Walk), table(cp_sim::Mode::Transit));
    let expected: Vec<u32> = g
        .world
        .zones
        .iter()
        .filter(|z| z.land_use == LandUse::Residential)
        .filter(|z| {
            let best = walk.times[z.id.index()]
                .deciseconds()
                .min(transit.times[z.id.index()].deciseconds());
            best > 3_600
        })
        .map(|z| z.id.0)
        .collect();
    let got: Vec<u32> = result.reports[0]
        .failing
        .iter()
        .map(|f| f.entity.id)
        .collect();
    assert_eq!(got, expected);
}

#[test]
fn shares_weight_zones_by_residents() {
    let (g, d, result) = run(
        "rule r at least 60% of residents must reach school within 9 min by walk\n\
         rule s at least 60% of zones must reach school within 9 min by walk",
        2,
    );
    let walk = d
        .accessibility
        .iter()
        .find(|t| t.kind == FacilityKind::School && t.mode == cp_sim::Mode::Walk)
        .unwrap();
    let ok = |i: usize| walk.times[i].deciseconds() <= 5_400;
    let met: u64 = g
        .world
        .zones
        .iter()
        .filter(|z| ok(z.id.index()))
        .map(|z| u64::from(z.residents))
        .sum();
    let total: u64 = g.world.zones.iter().map(|z| u64::from(z.residents)).sum();
    let share = result.reports[0].share.unwrap();
    assert_eq!((share.met, share.total), (met, total));
    assert_eq!(result.reports[0].passed, met * 1000 >= 600 * total);
    // Counting zones instead counts every zone once, residents or not.
    let zones = result.reports[1].share.unwrap();
    assert_eq!(zones.total as usize, g.world.zones.len());
}

#[test]
fn no_rules_fail_where_the_predicate_holds() {
    let (g, _, result) = run(
        "rule r no road may have class = arterial\nrule s every road must have class != arterial",
        1,
    );
    let arterials = g
        .world
        .roads
        .iter()
        .filter(|r| r.class == cp_world::RoadClass::Arterial)
        .count();
    assert_eq!(result.reports[0].failing.len(), arterials);
    assert_eq!(result.reports[0].failing, result.reports[1].failing);
}

#[test]
fn filters_on_names_and_times() {
    let (g, _, result) = run(
        &format!(
            "rule r every zone where district = \"{}\" must have jobs >= 0\n\
             rule s every line where headway > 5 min must have mode = bus",
            g_district(1)
        ),
        1,
    );
    let district = g
        .world
        .districts
        .iter()
        .find(|d| d.name == g_district(1))
        .unwrap()
        .id;
    let in_district = g
        .world
        .zones
        .iter()
        .filter(|z| z.district == district)
        .count();
    assert_eq!(result.reports[0].checked as usize, in_district);
    assert!(result.reports[0].passed);
    assert!(result.reports[1].checked > 0);
}

fn g_district(seed: u64) -> String {
    world(seed, WorldSize::Small).0.world.districts[0]
        .name
        .clone()
}

#[test]
fn broken_rules_are_reported_and_the_rest_still_run() {
    let (_, _, result) = run(
        "rule a every road must have lanes >= 1\nrule b every road must have lane >= 1\nrule c every hub must have limit > 0",
        1,
    );
    assert_eq!(result.reports.len(), 2);
    assert_eq!(result.diagnostics.len(), 1);
    assert_eq!(result.diagnostics[0].range.line, 2);
    assert_eq!(result.summary.rules, 2);
}

#[test]
fn checking_is_deterministic_and_pinned() {
    let (g, d) = world(42, WorldSize::Reference);
    let a = check(DEFAULT_RULES, &g.world, g.fingerprint, &d);
    let b = check(DEFAULT_RULES, &g.world, g.fingerprint, &d);
    assert_eq!(a, b);
    let summary: Vec<(String, bool, usize)> = a
        .reports
        .iter()
        .map(|r| (r.name.clone(), r.passed, r.failing.len()))
        .collect();
    assert_eq!(
        a.fingerprint.to_string(),
        "48e5adeca2d6f618ba35ae80dd250b2f",
        "{summary:#?}"
    );
}

/// Random input of every kind: never a panic, always a result.
#[test]
fn never_panics_on_random_input() {
    let (g, d) = world(1, WorldSize::Small);
    let mut rng = SeedRng::stream(Seed::new(7).unwrap(), "cp-rules/fuzz");
    let pieces = [
        "rule",
        "r",
        "every",
        "no",
        "at",
        "least",
        "95",
        "%",
        "of",
        "zone",
        "road",
        "hub",
        "line",
        "stop",
        "facility",
        "residents",
        "jobs",
        "where",
        "must",
        "may",
        "reach",
        "have",
        "within",
        "15",
        "min",
        "by",
        "walk",
        "or",
        "and",
        "not",
        "any",
        "mode",
        "hospital",
        "park",
        "use",
        "=",
        "<=",
        ">",
        "(",
        ")",
        "*",
        "-",
        "/",
        "+",
        "0.9",
        "capacity",
        "peak_load",
        "\"t\"",
        "soft",
        "weight",
        "0",
        "1e9",
        "#",
        "\n",
        "é",
        "≤",
        "\"",
        "headway",
        "residential",
        "true",
        "999999999999999999999999999999999",
        "s",
        "h",
        "!=",
        "!",
        "..",
        "0.",
    ];
    for _ in 0..3_000 {
        let n = rng.range_inclusive(0, 40);
        let mut source = String::new();
        for _ in 0..n {
            source.push_str(rng.pick(&pieces).copied().unwrap_or(""));
            if rng.chance(4, 5) {
                source.push(' ');
            }
        }
        let result = check(&source, &g.world, g.fingerprint, &d);
        for diagnostic in &result.diagnostics {
            assert!(diagnostic.range.from <= diagnostic.range.to, "{source:?}");
        }
    }
    for _ in 0..1_000 {
        let n = rng.range_inclusive(0, 64) as usize;
        let bytes: Vec<u8> = (0..n)
            .map(|_| u8::try_from(rng.below(256)).unwrap_or(0))
            .collect();
        let source = String::from_utf8_lossy(&bytes);
        let _ = check(&source, &g.world, g.fingerprint, &d);
    }
}

#[test]
fn oversized_files_are_refused() {
    let (_, diagnostics) = compile(&"#".repeat(crate::MAX_SOURCE_BYTES + 1));
    assert_eq!(diagnostics.len(), 1);
}
