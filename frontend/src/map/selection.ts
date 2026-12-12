import type { GeneratedWorld } from '../api/generated/engine-types'

/** Something on the map the inspector can describe. */
export type Selection =
  | { kind: 'zone'; id: number }
  | { kind: 'road'; id: number }
  | { kind: 'line'; id: number }
  | { kind: 'stop'; id: number }
  | { kind: 'facility'; id: number }

const KINDS = new Set(['zone', 'road', 'line', 'stop', 'facility'])

/** Reads a selection from an element's `data-kind` and `data-id` attributes. */
export function selectionFromElement(el: Element | null): Selection | null {
  const target = el?.closest('[data-kind]')
  if (!(target instanceof SVGElement)) return null
  const kind = target.dataset.kind
  const id = Number(target.dataset.id)
  if (!kind || !KINDS.has(kind) || !Number.isInteger(id)) return null
  return { kind, id } as Selection
}

export function sameSelection(a: Selection | null, b: Selection | null): boolean {
  return a?.kind === b?.kind && a?.id === b?.id
}

/** Reverse lookups the inspector needs, built once per world. */
export interface WorldIndex {
  linesByStop: number[][]
  hubByStop: Map<number, number>
  lineLengthM: number[]
}

export function buildIndex({ world }: GeneratedWorld): WorldIndex {
  const linesByStop: number[][] = world.stops.map(() => [])
  for (const line of world.lines) {
    for (const stop of line.stops) linesByStop[stop]?.push(line.id)
  }
  const hubByStop = new Map<number, number>()
  for (const hub of world.hubs) {
    for (const stop of hub.stops) hubByStop.set(stop, hub.id)
  }
  const roadLength = new Map<string, number>()
  for (const r of world.roads) {
    roadLength.set(`${r.a}-${r.b}`, r.length_m)
    roadLength.set(`${r.b}-${r.a}`, r.length_m)
  }
  const lineLengthM = world.lines.map((line) => {
    let total = 0
    for (let i = 1; i < line.path.length; i++) {
      total += roadLength.get(`${line.path[i - 1]}-${line.path[i]}`) ?? 0
    }
    return total
  })
  return { linesByStop, hubByStop, lineLengthM }
}
