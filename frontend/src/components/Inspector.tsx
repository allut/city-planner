import type { Analysis, GeneratedWorld } from '../api/generated/engine-types'
import { FACILITY_NAME, MODE_NAME, UNREACHABLE } from '../map/overlay'
import { LAND_USE_LABEL } from '../map/palette'
import type { Selection, WorldIndex } from '../map/selection'
import styles from './Sidebar.module.css'

const n = (v: number) => v.toLocaleString('en-US')
const km = (m: number) => `${(m / 1000).toFixed(1)} km`

const FACILITY_LABEL = {
  hospital: 'Hospital',
  school: 'School',
  fire_station: 'Fire station',
  park: 'Park',
} as const

const CAPACITY_UNIT = { hospital: 'beds', school: 'pupils', fire_station: 'crews', park: '' } as const

interface Props {
  generated: GeneratedWorld
  index: WorldIndex
  selection: Selection | null
  pinned: boolean
  analysis: Analysis | null
}

/** Details of whatever is under the pointer, or was last clicked. */
export function Inspector({ generated, index, selection, pinned, analysis }: Props) {
  const { world } = generated
  const details = selection ? describe(generated, index, selection, analysis) : null

  return (
    <section className={styles.section} aria-labelledby="inspector-title" aria-live="polite">
      <h2 id="inspector-title" className={styles.heading}>
        Details
      </h2>
      {!details ? (
        <p className={styles.empty}>Point at anything on the map to see its details. Click to keep them here.</p>
      ) : (
        <>
          <p className={styles.subject}>{details.title}</p>
          <p className={styles.kind}>
            {details.kind}
            {pinned && ' (selected; press Escape on the map to clear)'}
          </p>
          <dl className={styles.table}>
            {details.rows.map(([label, value]) => (
              <div key={label} className={styles.row}>
                <dt>{label}</dt>
                <dd>{value}</dd>
              </div>
            ))}
          </dl>
        </>
      )}
      <p className={styles.footnote}>
        Every name, place, number and cost here is generated for {world.meta.city}, which does not
        exist.
      </p>
    </section>
  )
}

interface Details {
  title: string
  kind: string
  rows: [string, string][]
}

const minutes = (ds: number) => (ds === UNREACHABLE ? 'none reachable' : `${(ds / 600).toFixed(1)} min`)
const perHour = (v: number) => `${Math.round(v).toLocaleString('en-US')}/h`
const share = (v: number) => `${Math.round(v * 100)}%`

function describe(
  { world }: GeneratedWorld,
  index: WorldIndex,
  sel: Selection,
  analysis: Analysis | null,
): Details | null {
  const derived = analysis?.derived
  switch (sel.kind) {
    case 'zone': {
      const z = world.zones[sel.id]
      if (!z) return null
      return {
        title: z.name,
        kind: `${LAND_USE_LABEL[z.land_use]} zone`,
        rows: [
          ['District', world.districts[z.district]?.name ?? '?'],
          ['Residents', n(z.residents)],
          ['Jobs', n(z.jobs)],
          // Nearest facility of each kind: walking, driving and transit times.
          ...(derived
            ? (['hospital', 'school', 'fire_station', 'park'] as const).map((kind): [string, string] => {
                const times = (['walk', 'car', 'transit'] as const).map((mode) => {
                  const t = derived.accessibility.find((a) => a.kind === kind && a.mode === mode)?.times[z.id]
                  return `${MODE_NAME[mode].replace(/^(On|By) /, '')} ${t === undefined ? '?' : minutes(t)}`
                })
                return [`Nearest ${FACILITY_NAME[kind].toLowerCase()}`, times.join(', ')]
              })
            : []),
        ],
      }
    }
    case 'road': {
      const r = world.roads[sel.id]
      if (!r) return null
      const cls = { arterial: 'Avenue', collector: 'Street', local: 'Local street' }[r.class]
      return {
        title: world.streets[r.street]?.name ?? '?',
        kind: `${cls} segment`,
        rows: [
          ['Length', `${n(r.length_m)} m`],
          ['Lanes', `${r.lanes} each way`],
          ['Speed limit', `${r.speed_kmh} km/h`],
          ['Capacity', `${n(r.capacity_vph)} vehicles/h each way`],
          ...((): [string, string][] => {
            const load = derived?.roads[r.id]
            if (!load) return []
            return [
              ['Peak traffic', `${perHour(load.flow_ab)} and ${perHour(load.flow_ba)}`],
              ['Busier way', `${share(load.volume_capacity)} of capacity`],
              ['Crossing time', `${load.time_ab_s.toFixed(0)} s and ${load.time_ba_s.toFixed(0)} s`],
            ]
          })(),
        ],
      }
    }
    case 'line': {
      const l = world.lines[sel.id]
      if (!l) return null
      return {
        title: l.name,
        kind: l.mode === 'tram' ? 'Tram line' : 'Bus line',
        rows: [
          ['Route length', km(index.lineLengthM[l.id] ?? 0)],
          ['Stops', n(l.stops.length)],
          ['Every', `${l.headway_s / 60} min`],
          ['Vehicle holds', `${n(l.vehicle_capacity)} passengers`],
          ...((): [string, string][] => {
            const load = derived?.lines[l.id]
            if (!load) return []
            return [
              ['Carries up to', perHour(load.capacity_pph)],
              ['Busiest stretch', `${perHour(load.peak_load)}, ${share(load.peak_ratio)} full`],
            ]
          })(),
        ],
      }
    }
    case 'stop': {
      const s = world.stops[sel.id]
      if (!s) return null
      const hubId = index.hubByStop.get(s.id)
      const hub = hubId === undefined ? undefined : world.hubs[hubId]
      const lines = (index.linesByStop[s.id] ?? []).map((id) => world.lines[id]?.name ?? '?')
      return {
        title: hub ? hub.name : s.name,
        kind: hub ? `Interchange at ${s.name}` : 'Stop',
        rows: [
          ['Lines', lines.join('; ')],
          ...(hub ? ([['Peak limit', `${n(hub.passenger_limit)} passengers/h`]] as [string, string][]) : []),
          ...((): [string, string][] => {
            const load = derived?.stops[s.id]
            if (!load) return []
            const rows: [string, string][] = [
              ['Boarding', perHour(load.boardings)],
              ['Leaving', perHour(load.alightings)],
            ]
            const hubLoad = hubId === undefined ? undefined : derived.hubs[hubId]
            if (hubLoad) rows.push(['Interchange use', `${perHour(hubLoad.passengers)}, ${share(hubLoad.ratio)} of limit`])
            return rows
          })(),
        ],
      }
    }
    case 'facility': {
      const f = world.facilities[sel.id]
      if (!f) return null
      const zone = world.zones[f.zone]
      const rows: [string, string][] = [['Zone', zone?.name ?? '?']]
      if (f.capacity != null) rows.push(['Capacity', `${n(f.capacity)} ${CAPACITY_UNIT[f.kind]}`])
      return { title: f.name, kind: FACILITY_LABEL[f.kind], rows }
    }
  }
}
