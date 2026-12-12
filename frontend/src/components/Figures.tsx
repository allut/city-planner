import type { WorldStats } from '../api/generated/engine-types'
import styles from './Sidebar.module.css'

const n = (v: number) => v.toLocaleString('en-US')

/** The world's headline figures, as computed by the engine. */
export function Figures({ stats }: { stats: WorldStats }) {
  const rows: [string, string][] = [
    ['Residents', n(stats.residents)],
    ['Jobs', n(stats.jobs)],
    ['Districts', n(stats.districts)],
    ['Zones', n(stats.zones)],
    ['Road segments', n(stats.road_segments)],
    ['Roads', `${n(stats.arterial_km + stats.collector_km + stats.local_km)} km`],
    ['Hospitals', n(stats.hospitals)],
    ['Schools', n(stats.schools)],
    ['Fire stations', n(stats.fire_stations)],
    ['Transit lines', `${n(stats.tram_lines)} tram, ${n(stats.bus_lines)} bus`],
    ['Stops', `${n(stats.stops)}, ${n(stats.hubs)} interchanges`],
  ]
  return (
    <section className={styles.section} aria-labelledby="figures-title">
      <h2 id="figures-title" className={styles.heading}>
        Figures
      </h2>
      <dl className={styles.table}>
        {rows.map(([label, value]) => (
          <div key={label} className={styles.row}>
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </section>
  )
}
