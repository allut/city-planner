import type { Analysis, EngineInfo, FacilityKind, GeneratedWorld, Mode, RuleCheck } from '../api/generated/engine-types'

export const engineInfo: EngineInfo = {
  name: 'cityplanner-engine',
  version: '0.1.0',
  synthetic: true,
  max_seed: 2 ** 53 - 1,
}

/** A hand-built two-zone world: small enough to read, complete enough to render every layer. */
export function tinyWorld(seed = 42): GeneratedWorld {
  const node = (id: number, x: number, y: number) => ({ id, pos: { x, y } })
  const road = (id: number, a: number, b: number, cls: 'arterial' | 'local', street: number) => ({
    id,
    street,
    a,
    b,
    class: cls,
    length_m: 300,
    lanes: cls === 'arterial' ? 2 : 1,
    speed_kmh: cls === 'arterial' ? 50 : 30,
    capacity_vph: cls === 'arterial' ? 3600 : 600,
  })
  return {
    fingerprint: `${seed.toString(16).padStart(2, '0')}${'a'.repeat(30)}`,
    stats: {
      residents: 1200,
      jobs: 660,
      districts: 1,
      zones: 2,
      residential_zones: 1,
      commercial_zones: 1,
      industrial_zones: 0,
      park_zones: 0,
      road_nodes: 4,
      road_segments: 4,
      arterial_km: 0,
      collector_km: 0,
      local_km: 1,
      hospitals: 1,
      schools: 0,
      fire_stations: 0,
      parks: 0,
      tram_lines: 1,
      bus_lines: 0,
      stops: 2,
      hubs: 1,
    },
    world: {
      meta: {
        city: 'Nimbrook',
        seed,
        size: 'small',
        generator_version: 1,
        synthetic: true,
        bounds: { min: { x: 0, y: 0 }, max: { x: 600, y: 300 } },
      },
      districts: [{ id: 0, name: 'Quillhaven', kind: 'centre', center: { x: 300, y: 150 } }],
      nodes: [node(0, 0, 0), node(1, 300, 0), node(2, 600, 0), node(3, 300, 300)],
      streets: [
        { id: 0, name: 'Velmere Avenue', class: 'arterial' },
        { id: 1, name: 'Orrin Lane', class: 'local' },
      ],
      roads: [road(0, 0, 1, 'arterial', 0), road(1, 1, 2, 'arterial', 0), road(2, 1, 3, 'local', 1), road(3, 0, 3, 'local', 1)],
      zones: [
        {
          id: 0,
          name: 'Quillhaven West',
          district: 0,
          land_use: 'residential',
          access_node: 0,
          centroid: { x: 150, y: 150 },
          outline: [
            { x: 0, y: 0 },
            { x: 300, y: 0 },
            { x: 300, y: 300 },
            { x: 0, y: 300 },
          ],
          residents: 1200,
          jobs: 60,
        },
        {
          id: 1,
          name: 'Quillhaven East',
          district: 0,
          land_use: 'commercial',
          access_node: 2,
          centroid: { x: 450, y: 150 },
          outline: [
            { x: 300, y: 0 },
            { x: 600, y: 0 },
            { x: 600, y: 300 },
            { x: 300, y: 300 },
          ],
          residents: 0,
          jobs: 600,
        },
      ],
      facilities: [{ id: 0, name: 'Garrow Hospital', kind: 'hospital', zone: 1, capacity: 20 }],
      stops: [
        { id: 0, name: 'Velmere Avenue / Orrin Lane', node: 0 },
        { id: 1, name: 'Velmere Avenue', node: 2 },
      ],
      lines: [
        {
          id: 0,
          name: 'Tram T1: Quillhaven – Quillhaven',
          mode: 'tram',
          path: [0, 1, 2],
          stops: [0, 1],
          headway_s: 360,
          vehicle_capacity: 220,
        },
      ],
      hubs: [{ id: 0, name: 'Central Interchange', stops: [0], passenger_limit: 4000 }],
    },
  }
}

/**
 * Derived state for `tinyWorld`: the hospital is in the east zone, 600 m
 * from the west zone; there are no schools, fire stations or parks.
 */
export function tinyAnalysis(seed = 42): Analysis {
  const unreachable = 4_294_967_295
  const kinds: FacilityKind[] = ['hospital', 'school', 'fire_station', 'park']
  const modes: Mode[] = ['walk', 'car', 'transit']
  const hospital: Record<Mode, number> = { walk: 4320, car: 432, transit: 2400 }
  return {
    world: tinyWorld(seed).fingerprint,
    fingerprint: `${'b'.repeat(30)}${seed.toString(16).padStart(2, '0')}`,
    synthetic: true,
    derived: {
      accessibility: kinds.flatMap((kind) =>
        modes.map((mode) => ({
          kind,
          mode,
          times: kind === 'hospital' ? [hospital[mode], 0] : [unreachable, unreachable],
        })),
      ),
      demand: { trips: 264, walk_trips: 40, car_trips: 160, transit_trips: 64, vehicles: 133.3 },
      assignment: {
        converged: true,
        iterations: 3,
        relative_gap: 0.00002,
        vehicle_hours: 3.2,
        vehicle_km: 80,
        max_volume_capacity: 0.95,
      },
      roads: [
        { road: 0, flow_ab: 120, flow_ba: 0, time_ab_s: 22, time_ba_s: 21.6, volume_capacity: 0.033 },
        { road: 1, flow_ab: 120, flow_ba: 0, time_ab_s: 22, time_ba_s: 21.6, volume_capacity: 0.033 },
        { road: 2, flow_ab: 0, flow_ba: 0, time_ab_s: 36, time_ba_s: 36, volume_capacity: 0 },
        { road: 3, flow_ab: 570, flow_ba: 13, time_ab_s: 41, time_ba_s: 36, volume_capacity: 0.95 },
      ],
      stops: [
        { stop: 0, boardings: 64, alightings: 0 },
        { stop: 1, boardings: 0, alightings: 64 },
      ],
      lines: [{ line: 0, capacity_pph: 2200, segment_loads: [64], peak_load: 64, peak_ratio: 0.029 }],
      hubs: [{ hub: 0, passengers: 64, passenger_limit: 4000, ratio: 0.016 }],
      transit_walked_instead: 0,
    },
  }
}

export const tinyRules = `rule hospital_access "Every home within 15 minutes of a hospital"
  every zone where use = residential
  must reach hospital within 15 min by any mode

rule road_load
  every road
  must have peak_load <= 0.9 * capacity
`

/**
 * The engine's answer for `tinyWorld`: hospital access passes, road 3 runs
 * at 95% of capacity. A source with `hospitl` gets one error instead.
 */
export function tinyRuleCheck(source: string, seed = 42): RuleCheck {
  const world = tinyWorld(seed).fingerprint
  const at = source.indexOf('hospitl')
  if (at >= 0) {
    return {
      diagnostics: [
        {
          level: 'error',
          message: 'unknown facility `hospitl`',
          help: 'did you mean `hospital`?',
          range: { from: at, to: at + 7, line: 3, column: 16 },
        },
      ],
      reports: [],
      summary: { rules: 0, passing: 0, hard_failing: 0, soft_failing: 0 },
      world,
      fingerprint: 'c'.repeat(32),
      synthetic: true,
    }
  }
  return {
    diagnostics: [],
    reports: [
      {
        name: 'hospital_access',
        title: 'Every home within 15 minutes of a hospital',
        soft: false,
        weight: 1,
        quantifier: { kind: 'every' },
        subject: 'zones',
        passed: true,
        checked: 1,
        failing: [],
        share: null,
        observed_label: 'minutes to the nearest hospital by walk or car or transit',
        limit_label: '15 min',
        unit: 'min',
        reads: [{ kind: 'world' }],
      },
      {
        name: 'road_load',
        title: null,
        soft: false,
        weight: 1,
        quantifier: { kind: 'every' },
        subject: 'roads',
        passed: false,
        checked: 4,
        failing: [{ entity: { kind: 'road', id: 3 }, observed: 570, limit: 540 }],
        share: null,
        observed_label: 'peak_load',
        limit_label: '0.9 * capacity',
        unit: null,
        reads: [{ kind: 'world' }, { kind: 'road_loads' }],
      },
    ],
    summary: { rules: 2, passing: 1, hard_failing: 1, soft_failing: 0 },
    world,
    fingerprint: 'd'.repeat(32),
    synthetic: true,
  }
}
