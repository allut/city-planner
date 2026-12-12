import type { Analysis } from '../api/generated/engine-types'
import styles from './Sidebar.module.css'

const n = (v: number) => Math.round(v).toLocaleString('en-US')
const pct = (v: number) => `${Math.round(v * 100)}%`

/** The engine's peak-hour model of the world, in a few headline numbers. */
export function PeakHour({ analysis }: { analysis: Analysis }) {
  const { demand, assignment, lines, hubs } = analysis.derived
  const share = (v: number) => (demand.trips > 0 ? pct(v / demand.trips) : '–')
  const busiestLine = Math.max(0, ...lines.map((l) => l.peak_ratio))
  const busiestHub = Math.max(0, ...hubs.map((h) => h.ratio))
  const rows: [string, string][] = [
    ['Trips', `${n(demand.trips)} per hour`],
    ['By car', `${share(demand.car_trips)}, ${n(demand.vehicles)} vehicles`],
    ['By transit', share(demand.transit_trips)],
    ['On foot', share(demand.walk_trips)],
    ['Time on the road', `${n(assignment.vehicle_hours)} vehicle-hours`],
    ['Busiest road', `${pct(assignment.max_volume_capacity)} of capacity`],
    ['Busiest line', `${pct(busiestLine)} of capacity`],
  ]
  if (hubs.length > 0) rows.push(['Busiest interchange', `${pct(busiestHub)} of its limit`])
  rows.push([
    'Traffic model',
    assignment.converged
      ? `settled after ${assignment.iterations} ${assignment.iterations === 1 ? 'round' : 'rounds'}`
      : `not settled (gap ${(assignment.relative_gap * 100).toFixed(2)}%)`,
  ])

  return (
    <section className={styles.section} aria-labelledby="peak-title">
      <h2 id="peak-title" className={styles.heading}>
        Peak hour
      </h2>
      <dl className={styles.table}>
        {rows.map(([label, value]) => (
          <div key={label} className={styles.row}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
        <div className={styles.row}>
          <dt>Fingerprint</dt>
          <dd>
            <code
              className={styles.code}
              data-testid="analysis-fingerprint"
              title="The same world always gives this fingerprint, on any machine."
            >
              {analysis.fingerprint}
            </code>
          </dd>
        </div>
      </dl>
    </section>
  )
}
