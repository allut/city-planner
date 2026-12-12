import type { GeneratedWorld } from '../api/generated/engine-types'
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
}

/** Details of whatever is under the pointer, or was last clicked. */
export function Inspector({ generated, index, selection, pinned }: Props) {
  const { world } = generated
  const details = selection ? describe(generated, index, selection) : null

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

function describe({ world }: GeneratedWorld, index: WorldIndex, sel: Selection): Details | null {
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
