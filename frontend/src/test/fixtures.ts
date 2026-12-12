import type { EngineInfo, GeneratedWorld } from '../api/generated/engine-types'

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
