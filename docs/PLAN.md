# City Planner Engine: Plan

> Status: Phases 0–4 (planning, foundations, world generator, derived state, rules language) complete; Phase 5 (metropolis) next. Written 2026-12-12. This document is the source of truth for scope, architecture and phase exit criteria. Change it deliberately.

## 1. What we are building

A planning engine for a fictional city that keeps growing. Each change to the city updates the state derived from it: traffic, travel times, facility load, transit crowding. Rules written in a small zoning language check that derived state, and every broken rule is a violation the engine must resolve. Resolving it changes the city, which can break another rule. The engine follows that chain until no rule is broken or a budget runs out, and at each step it picks the cheapest effective remedy.

Example chain:

1. A residential area, *Brindlewick East*, adds 4,000 residents.
2. *Ashvale Ring* rises to 1.3× capacity at peak, breaking `road_load`.
3. The engine compares remedies: widen Ashvale Ring, build the *Corran Bypass*, or add a bus line. The bypass and the bus line together cost least and clear the violation.
4. The new bus line pushes *Central Interchange* above its passenger limit, breaking `hub_crowding`.
5. The engine splits the hub into two smaller hubs. Every rule passes, and the chain ends.

The engine records each step with a link to the step that caused it, so the UI can show *why* the city looks the way it does.

## 2. Success criteria

These criteria are measurable. Phase 7 (Validator) builds the harness that checks them, and CI enforces them from then on.

### S1: Incremental updates within 1% of a full recompute

**Definition (agreed 2026-12-12).** After any change, the engine updates derived state *incrementally*: it repairs only what the change could affect. A *full recompute* rebuilds all derived state from scratch on the same world. The two must agree as follows:

| Quantity | Tolerance |
|---|---|
| Discrete results: which rules pass, the set of violations, every travel time | **Exactly equal** |
| Continuous results: link flows, total vehicle-hours, hub passenger loads | **≤ 1% relative error**, per value (with an absolute floor for near-zero values) and in aggregate |
| Plan cost: the resolver's plan when fed incremental state vs full state | **≤ 1% apart** |

Continuous results need a tolerance because traffic assignment is iterative. A warm start from the previous flows and a cold start converge to slightly different points within the convergence gap. Travel times are computed in integer arithmetic (see S2), so they can match exactly.

The comparison always runs on the *same world state*. It does not compare two different histories, because the resolver is path-dependent by design.

**Speed.** An incremental update must also be much cheaper than a full recompute, or it is pointless. Target: ≥ 10× faster for a single local change on the **metropolis world** (about 4 million residents, built in Phase 5). **Baseline (Phase 3, 2026-12-12), on the 50k-resident reference world:** a full recompute takes about 100 ms in a release build (`cp analyze 42 --repeat 3`): networks 2 ms, accessibility 1.5 ms, zone-to-zone time tables 50 ms, demand 0.4 ms, traffic assignment 30 ms, transit loading 14 ms. Phase 5 records the metropolis baseline, which the ≥ 10× target is then measured against. On either world, the zone-to-zone time tables are the first thing the incremental path must avoid rebuilding.

### S2: Determinism

The same inputs must give **byte-identical** output across runs, threads and operating systems (CI runs on Linux and Windows). The inputs are seed, generator version, rule pack and change log. How the engine guarantees that:

- **One RNG, seeded explicitly:** `ChaCha8Rng` from the seed, with sub-streams derived per subsystem, so adding a feature doesn't shift every later random draw. The engine never reads entropy, clocks or the environment.
- **No hash-order dependence:** use `BTreeMap`/`BTreeSet` or sorted `Vec`s keyed by dense integer IDs. `HashMap` is allowed for lookup only, never iterated. A clippy `disallowed-types` lint enforces this.
- **Integer travel times:** fixed-point deciseconds (`u32`). Shortest paths break ties by `(cost, node_id)`.
- **Floats used carefully:** used only where unavoidable (traffic assignment). They are computed serially in a fixed order. The BPR curve's `(v/c)^4` is plain multiplication, and the engine avoids `powf`, the platform's transcendental functions and FMA, so results stay bit-identical across platforms. Where the model needs `e^x` (the logit demand model), it uses `cp_core::math::exp`, built from basic IEEE 754 operations only.
- **Parallelism with ordered results:** if `rayon` is used, results are collected by index and reduced in a fixed order.
- **Golden hashes:** a stable hash of the world plus derived state after N ticks, for fixed seeds, is checked into tests.

### S3: Clearly fictional data

Follows the event-radar convention: nothing should be mistakable for real data or PII.

- **No individuals:** population exists only as aggregate counts per zone. No person, household or name is ever generated.
- **Generated names only:** places come from a syllable generator with a fixed invented inventory (e.g. *Velmora*, *Quillhaven*, *Ashvale*). A denylist test rejects real major-city and country names. The default city is **Nimbrook**, and the page and API never call it anything else.
- **Abstract coordinates:** metres on a local plane from an origin at (0, 0). No latitude or longitude, so the city cannot be laid onto a real map.
- **Invented currency:** costs are in **credits (cr)**, a made-up unit, so they read as model outputs rather than real construction estimates.
- **Reserved domains:** any URL or email (fictional contractors, agencies) uses RFC 2606 `.example` domains.
- **Labelled everywhere:** every API response and export carries `"synthetic": true`, and the UI shows a persistent "Synthetic world" badge.

## 3. Architecture

```
React + TS (Vite)  ──HTTP/JSON──▶  FastAPI  ──in-process (PyO3)──▶  Rust engine
   map, rules editor,               sessions, persistence,              world, rules, sim,
   cascade timeline, validator      replay, API schema                  resolver, validator
```

### Rust ↔ Python bridge: PyO3 extension built with maturin

The engine compiles to a Python module, `cityplanner_engine`, that FastAPI imports directly. PyO3 supports CPython 3.9–3.15, so the local Python 3.14 works. Long engine calls run inside `Python::detach` (formerly `allow_threads`), so other requests keep being served while they run. FastAPI calls them through a threadpool.

Rejected alternatives: a separate Rust HTTP service (two deployables, plus a network hop for every what-if evaluation), and a subprocess CLI (process spawn and serialization on every call).

### Persistence: event sourcing

Because the engine is deterministic, a world is fully described by `(seed, generator_version, rule_pack, change_log)`. The backend stores only that, in SQLite for the MVP, and rebuilds state by replay, with periodic snapshots for speed. Undo, timeline scrubbing and bug reports therefore come for free: a bug report is just a seed and a log.

### Shared types

Rust structs are the source of truth. `schemars` emits a JSON Schema, which code generators turn into Pydantic models (`datamodel-code-generator`) and TypeScript types (`json-schema-to-typescript`). The generated files are committed and checked in CI, as event-radar does with `shared/`.

### Repository layout

```
city-planner/
├── engine/                 Cargo workspace
│   └── crates/
│       ├── cp-core/        IDs, fixed-point time, deterministic RNG and collections, stable hashing
│       ├── cp-world/       the city model, consistency checks, road graph
│       ├── cp-worldgen/    seeded fictional world generator and name generator
│       ├── cp-api/         every client-facing type, bundled into one JSON Schema
│       ├── cp-sim/         derived state: routing, accessibility, demand, traffic assignment, transit load
│       ├── cp-rules/       zoning language: lexer, parser, type checker, IR, evaluator
│       ├── cp-resolve/     remedy catalog, cost model, resolver
│       ├── cp-engine/      changes, cascade loop, causal event log, incremental orchestration
│       ├── cp-validate/    differential harness (incremental vs full), determinism checks
│       ├── cp-cli/         run scenarios, benchmarks and golden tests from the shell
│       └── cp-py/          PyO3 bindings → `cityplanner_engine`
├── backend/                FastAPI app, SQLite, pytest
├── frontend/               Vite + React + TypeScript, Vitest
├── shared/                 JSON Schema, generated types, example rule packs
├── docs/                   this plan, ADRs, language reference, glossary
└── .github/workflows/      CI: Rust, Python and frontend checks; Linux + Windows matrix
```

## 4. Domain model (first cut)

| Concept | Meaning |
|---|---|
| **Zone** | A parcel cluster with a land use (residential, commercial, industrial, civic, park), residents, jobs and a centroid |
| **Road segment** | A graph edge with length, lanes, free-flow speed and capacity (veh/h) |
| **Transit line** | An ordered list of stops, with mode (bus, tram, metro), headway and vehicle capacity |
| **Hub** | A stop shared by several lines, with a passenger limit |
| **Facility** | Hospital, school, fire station, etc., with a zone and a capacity |
| **Change** | An input event: grow a zone, rezone, add or close a facility, a demand shock |
| **Derived state** | Everything computed from the world: shortest-path trees, accessibility, OD demand, link flows, hub loads |
| **Rule** | A compiled zoning statement that evaluates to violations |
| **Remedy** | A candidate intervention with a cost: widen road, new road, new line, raise frequency, split hub, new facility |
| **Cascade** | The causal chain of violations and remedies set off by one change |

Simulation model, deliberately simple and swappable:

- **Demand:** a gravity model from residents to jobs and services.
- **Traffic:** static user-equilibrium assignment by Frank-Wolfe with BPR link costs, for one representative peak hour.
- **Transit:** all-or-nothing loading on the transit graph, with a car/transit split by a logit on travel time.

## 5. The zoning language

Rules read like the planning statements they encode. First sketch:

```text
# rules/nimbrook-default.cpr
rule hospital_access "Every home within 15 minutes of a hospital"
  every zone where use = residential
  must reach hospital within 15 min by any mode

rule school_access
  at least 95% of residents
  must reach school within 20 min by walk or transit

rule road_load
  every road
  must have peak_load <= 0.9 * capacity

rule hub_crowding
  every hub
  must have peak_passengers <= limit

rule green_space soft weight 0.5
  every zone where use = residential
  must reach park within 10 min by walk
```

- **Shape:** quantifier (`every`, `no`, `at least N%`) + subject (an entity type with a `where` filter) + predicate (`reach X within T by modes`, or a comparison over attributes).
- **Hard and soft rules:** hard rules (the default) must hold. Soft rules add weighted penalty to the resolver's objective.
- **Compilation:** each rule compiles to an IR that declares the derived quantities it reads, such as "accessibility to `hospital` over modes {walk, transit, car}" or "peak load per road". That dependency declaration is what makes incremental evaluation possible. When a change dirties a quantity, only the rules that read it are re-evaluated, and only over the entities affected.
- **Implementation:** a hand-written lexer and recursive-descent parser, with spanned, human-readable errors ("unknown facility type `hospitl`, did you mean `hospital`?"). No parser-generator dependency.
- **Later:** remedy constraints (`allow remedies widen_road, new_line for road_load`) and cost overrides, in the same language.

## 6. Engine core

### Cascade loop

```
apply change
loop (until no hard violations, or depth/budget cap reached):
    update derived state        (incremental, or full in validation mode)
    evaluate affected rules  →  violations
    for each violation (deterministic order: severity, then rule, then entity id):
        generate candidate remedies from the catalog
        score each by what-if evaluation: violation reduction and side effects per credit
    choose a remedy set (greedy MVP; beam/local search in Phase 9)
    apply the remedies, logging each one with a link to the violation it addresses
```

### Incremental strategy (Phase 8)

| Derived quantity | Incremental technique |
|---|---|
| Shortest-path trees and accessibility | Multi-source Dijkstra per facility type, repaired with a bounded re-relaxation from the changed edges (dynamic SSSP). Exact, because times are integers. |
| OD demand | Recompute only the rows and columns of changed zones |
| Traffic assignment | Warm-start Frank-Wolfe from the previous flows and stop at the same relative-gap threshold. This is the one approximate part, and it is why S1 has a 1% tolerance. |
| Transit load | Reload only the OD pairs whose paths touch changed lines or stops |
| Rule evaluation | A dependency graph from the rule IR, so only dirty (rule, entity) pairs are re-evaluated |

The resolver's what-if evaluations reuse the same incremental machinery on a copy-on-write overlay of the world. Incrementality therefore pays off twice: once for real changes, and many times per resolution step.

## 7. Phases

Each phase ends with a demonstrable result and exit criteria that CI can check.

| # | Phase | Delivers | Exit criteria |
|---|---|---|---|
| 0 | **Planning** | This plan, glossary, ADRs for the key decisions | Plan agreed, open questions answered |
| 1 | **Foundations** | Toolchains, git, Cargo workspace, `cp-core`, PyO3 "hello engine" from FastAPI to React, CI on Linux + Windows, pre-commit hooks, type codegen | Browser shows an engine-computed value; CI is green; a determinism smoke test passes on both OSes |
| 2 | **World generator** | Seeded Nimbrook: districts, road hierarchy, zones, facilities, transit lines, name generator; read-only map view | Same seed gives byte-identical world JSON on both OSes; name denylist test passes; golden hashes checked in |
| 3 | **Derived state (full)** | Routing, accessibility, demand, traffic assignment, transit load; heat-map overlays in the UI | Sanity tests on hand-built micro-worlds; performance baseline recorded |
| 4 | **Rules language** | Grammar, parser, type checker, IR, evaluator, default rule pack, CodeMirror editor with highlighting and inline errors | Editing a rule in the UI updates violations; parser fuzzed with `cargo-fuzz` (no panics) |
| 5 | **Metropolis** | A third world size, `metropolis`: about 4 million residents in a region 50–80 km across, with several centres, suburbs and a density gradient. Motorways and ring roads, avenues and main streets (local streets folded into each zone's connection to the network), about 40–60k road segments and 2,000–3,000 zones of about 1 km. Metro or rail as a transit mode. Derived state fast enough at that scale: ordered parallel searches, and a faster equilibrium method if Frank–Wolfe is too slow. Canvas or WebGL map rendering with less detail when zoomed out | Metropolis worlds pass `check` and match golden fingerprints on both OSes; full-recompute baseline recorded; the map stays responsive on a metropolis world; small and reference worlds unchanged |
| 6 | **Engine MVP** | Changes, remedy catalog and cost model, greedy resolver, cascade loop, causal log, timeline and cascade view in the UI. Full recompute every step, correctness first. | The "new district" scenario gives a plausible multi-step chain that ends with all hard rules passing, and is identical across runs |
| 7 | **Validator** | Differential harness (incremental vs full, initially full vs full), determinism checker, proptest-generated change sequences, Criterion benchmarks, validator panel in the UI | The harness runs in CI and reports per-quantity error |
| 8 | **Incremental engine** | Dirty tracking, dynamic SSSP, warm-start assignment, incremental rule evaluation, what-if overlays | **S1 and S2 pass** over ≥ 50 seeds × 200 random changes; ≥ 10× speedup on single local changes on the metropolis world |
| 9 | **Adjustments** | Resolver quality: beam or local search; optimality gap measured against exhaustive search on small worlds; cost-model tuning; performance work | Plan cost improves measurably over greedy; S1/S2 still pass |
| 10 | **Polish** | Scenario save/load and export, timeline scrubbing, language reference docs, one-command local setup | A fresh clone runs locally from the README alone |

The validator comes *before* the incremental engine on purpose. Incremental code is then built against a working oracle, test-first, rather than checked after the fact.

## 8. Risks

| Risk | Mitigation |
|---|---|
| Warm-started equilibrium drifts beyond 1% on large changes | Tighter relative-gap threshold on incremental runs; automatic fallback to a full recompute when the change's footprint exceeds a threshold |
| Cross-platform float differences break S2 | Integer travel times; serial float reductions; no `powf`/FMA; Linux + Windows golden hashes in CI from Phase 1 |
| Greedy resolver makes silly choices ("widen every road") | Remedy scoring includes induced side-effects through what-if evaluation; Phase 9 beam search plus an optimality-gap benchmark |
| Cascades that never end (A fixes B breaks A) | Depth and budget caps, cycle detection on (rule, entity) pairs, and an "unresolved" outcome surfaced in the UI |
| The DSL grows into a general-purpose language | Keep it declarative: no loops, no user functions; extend only with new predicates and entity types |
| Windows Rust toolchain friction | MSVC Build Tools + rustup set up in Phase 1, with a devcontainer as a fallback |

## 9. Decisions

| Date | Decision |
|---|---|
| 2026-12-12 | The S1 definition in §2 is accepted. |
| 2026-12-12 | Local-only for now: no deployment target. Phase 10 ships a documented local setup instead. |
| 2026-12-12 | Public GitHub repository `city-planner`, MIT license. |
| 2026-12-12 | Toolchain: Rust stable (1.100.1, `x86_64-pc-windows-msvc`) through rustup, with Visual Studio 2022 Build Tools (C++ workload). 2022 rather than 2026, because Rust's and maturin's MSVC detection is long proven against it. PyO3 0.30 and maturin 1.16 were verified building a CPython 3.14 extension. |
| 2026-12-12 | Phase 1: the API across Rust → Python is JSON strings validated by Pydantic models generated from the Rust types' JSON Schema, not PyO3 classes. One schema then drives Python and TypeScript, and the boundary is checked on every call. |
| 2026-12-12 | Phase 1: the Vite template's oxlint replaces ESLint, and TanStack Query handles server state in the frontend. |
| 2026-12-12 | Phase 2: the city model lives in its own crate, `cp-world`, because the simulation, rules and resolver all read it; `cp-api` bundles client-facing types so `cp-core` stays dependency-free. |
| 2026-12-12 | Phase 2 (revised): the reference world is 50,000 residents on a 63×63 lattice of 150 m blocks: about 5,000 road segments, 160 zones of 600 m, 9 districts and 9 lines. The denser grid keeps the city about 9 km across instead of tripling its area. Generator version 2. |
| 2026-12-12 | Phase 4: quantifiers pair with verbs: `every … must`, `no … may`, `at least N% of … must`. `residents` and `jobs` count zones by their population or jobs, and shares are compared in whole numbers (`met × 1000 ≥ tenths × total`), so which rules pass is exact, as S1 requires. The language reference is docs/RULES.md. |
| 2026-12-12 | Phase 4: errors carry UTF-16 offsets, which CodeMirror uses, as well as line and column. A rule with errors is skipped and the rest still run. The editor only highlights; every error comes from the engine. |
| 2026-12-12 | Phase 4: the Python module holds a `Model` (one world and its derived state), and the backend caches it per seed and size. Checking the default pack then takes about 0.2 ms, which is fast enough to check while typing. |
| 2026-12-12 | Phase 4: the cargo-fuzz target (engine/fuzz) is a workspace of its own and runs for two minutes on each CI run with a nightly toolchain. A deterministic random-input test runs in the ordinary test suite on both OSes. |
| 2026-12-12 | A metropolis-scale world (about 4 million residents) becomes Phase 5, after the rules language, because the rules don't depend on city size. It is a third world size: small and reference stay as fast worlds for tests and development, and keep their fingerprints. The S1 speed target is measured on the metropolis. Later phases are renumbered. |
| 2026-12-12 | Phase 3: demand is one logit model for destination and mode together: a destination pulls `jobs × Σ e^U` over walk, car and transit, and mode shares are `e^U_m / Σ e^U`. Constants are set so the reference world splits about 60% car, 25% transit, 15% walk at 0.3 peak-hour trips per resident. The baseline city is uncongested (busiest road about 40% of capacity); growth scenarios in Phase 6 load it. |
| 2026-12-12 | Phase 3: `e^x` is computed by `cp_core::math::exp` (Cody–Waite reduction and a degree-13 series, only + − × ÷), within 1e-15 of the platform's and identical on every platform. Golden bit patterns pin it. |
| 2026-12-12 | Phase 3: transit loading is all-or-nothing on the fastest walk-and-ride path, with half the headway as the wait; there is no crowding feedback yet. Traffic assignment is Frank–Wolfe to a relative gap of 1e-4. |
| 2026-12-12 | Phase 3: the analysis is a separate endpoint (`/api/analysis`) carrying the fingerprint of the world it was computed from, so the map draws first and the UI never paints one world with another world's figures. |
| 2026-12-12 | Phase 2: the generator uses no floating point at all. Distances are integer square roots, compass directions use integer slope tests, and totals are apportioned by largest remainder. |
| 2026-12-12 | Phase 2: the API serves the engine's own bytes after validating them. Re-serializing through Pydantic reorders fields, which would break byte-identical output. World responses are not HTTP-cached long-term, because the URL does not name the engine build. |

## 10. Open questions

None at the moment.
