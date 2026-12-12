import type { LandUse, RoadClass } from '../api/generated/engine-types'

export const LAND_USE_FILL: Record<LandUse, string> = {
  residential: 'var(--use-residential)',
  commercial: 'var(--use-commercial)',
  industrial: 'var(--use-industrial)',
  park: 'var(--use-park)',
}

export const LAND_USE_LABEL: Record<LandUse, string> = {
  residential: 'Residential',
  commercial: 'Commercial',
  industrial: 'Industrial',
  park: 'Park',
}

export const ROAD_STYLE: Record<RoadClass, { stroke: string; width: number }> = {
  arterial: { stroke: 'var(--road-arterial)', width: 3 },
  collector: { stroke: 'var(--road-collector)', width: 1.8 },
  local: { stroke: 'var(--road-local)', width: 0.9 },
}

/** Transit line colours, chosen apart from the four land-use colours. */
const LINE_COLOURS = [
  '#0f766e',
  '#be185d',
  '#1d4ed8',
  '#9a3412',
  '#0e7490',
  '#86198f',
  '#475569',
  '#166534',
  '#854d0e',
]

export function lineColour(lineId: number): string {
  return LINE_COLOURS[lineId % LINE_COLOURS.length] ?? '#475569'
}
