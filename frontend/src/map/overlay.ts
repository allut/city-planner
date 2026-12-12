import type { Analysis, FacilityKind, Mode, TransitLine, World } from '../api/generated/engine-types'

/** What the map colours: land use, or one of the engine's derived values. */
export type Overlay =
  | { kind: 'land_use' }
  | { kind: 'access'; facility: FacilityKind; mode: Mode }
  | { kind: 'traffic' }
  | { kind: 'transit' }

/** The zoning rules' benchmark: "within 15 minutes" (docs/PLAN.md). */
export const ACCESS_TARGET_MIN = 15

/** Upper edges of each class; one more class catches everything above. */
export const ACCESS_BREAKS_MIN = [5, 10, 15, 20, 30]
export const LOAD_BREAKS = [0.2, 0.4, 0.6, 0.8, 1]

/** One survey-blue ramp, light (little) to dark (a lot); flipped in dark mode by CSS. */
export const RAMP = ['var(--seq-1)', 'var(--seq-2)', 'var(--seq-3)', 'var(--seq-4)', 'var(--seq-5)', 'var(--seq-6)']

/** A travel time the engine marks as impossible (u32::MAX deciseconds). */
export const UNREACHABLE = 4_294_967_295

export function classOf(value: number, breaks: number[]): number {
  const i = breaks.findIndex((edge) => value <= edge)
  return i === -1 ? breaks.length : i
}

/** Minutes to the nearest facility, per zone, or null when there is none. */
export function accessMinutes(analysis: Analysis, facility: FacilityKind, mode: Mode): (number | null)[] {
  const table = analysis.derived.accessibility.find((t) => t.kind === facility && t.mode === mode)
  return (table?.times ?? []).map((ds) => (ds === UNREACHABLE ? null : ds / 600))
}

/** Labels for a set of class breaks, e.g. "Up to 5 min", "5–10 min", "Over 30 min". */
export function classLabels(breaks: number[], format: (v: number) => string, unit: string): string[] {
  const labels = breaks.map((edge, i) =>
    i === 0 ? `Up to ${format(edge)}${unit}` : `${format(breaks[i - 1] ?? 0)}–${format(edge)}${unit}`,
  )
  labels.push(`Over ${format(breaks[breaks.length - 1] ?? 0)}${unit}`)
  return labels
}

/**
 * A line's path cut at its stops: element `i` runs from stop `i` to stop
 * `i + 1`, matching the engine's `segment_loads`.
 */
export function lineSegments(world: World, line: TransitLine): number[][] {
  const segments: number[][] = []
  let at = 0
  for (let i = 1; i < line.stops.length; i++) {
    const target = world.stops[line.stops[i] ?? -1]?.node
    const segment = [line.path[at] ?? 0]
    while (at < line.path.length - 1 && line.path[at] !== target) {
      at += 1
      segment.push(line.path[at] ?? 0)
    }
    segments.push(segment)
  }
  return segments
}

export const FACILITY_NAME: Record<FacilityKind, string> = {
  hospital: 'Hospital',
  school: 'School',
  fire_station: 'Fire station',
  park: 'Park',
}

export const MODE_NAME: Record<Mode, string> = {
  walk: 'On foot',
  car: 'By car',
  transit: 'By transit',
}
