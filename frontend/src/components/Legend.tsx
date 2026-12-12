import type { Layers } from '../map/WorldMap'
import { LAND_USE_FILL, LAND_USE_LABEL } from '../map/palette'
import styles from './Sidebar.module.css'

interface Props {
  layers: Layers
  onChange: (layers: Layers) => void
}

/** What each mark means; each group's checkbox shows or hides it on the map. */
export function Legend({ layers, onChange }: Props) {
  const toggle = (key: keyof Layers) => onChange({ ...layers, [key]: !layers[key] })
  const check = (key: keyof Layers, label: string) => (
    <label className={styles.toggle}>
      <input type="checkbox" checked={layers[key]} onChange={() => toggle(key)} />
      {label}
    </label>
  )

  return (
    <section className={styles.section} aria-labelledby="legend-title">
      <h2 id="legend-title" className={styles.heading}>
        Legend
      </h2>

      {check('zones', 'Land use')}
      <ul className={styles.keys}>
        {(['residential', 'commercial', 'industrial', 'park'] as const).map((use) => (
          <li key={use}>
            <span className={styles.swatch} style={{ background: LAND_USE_FILL[use] }} />
            {LAND_USE_LABEL[use]}
          </li>
        ))}
      </ul>

      {check('roads', 'Roads')}
      <ul className={styles.keys}>
        <li>
          <span className={styles.rule} style={{ height: 3, background: 'var(--road-arterial)' }} />
          Avenue
        </li>
        <li>
          <span className={styles.rule} style={{ height: 2, background: 'var(--road-collector)' }} />
          Street
        </li>
        <li>
          <span className={styles.rule} style={{ height: 1, background: 'var(--road-local)' }} />
          Local street
        </li>
      </ul>

      {check('transit', 'Transit')}
      <ul className={styles.keys}>
        <li>
          <span className={styles.rule} style={{ height: 5, background: 'var(--ink)' }} />
          Tram line
        </li>
        <li>
          <span className={styles.ruleDashed} />
          Bus line
        </li>
        <li>
          <span className={styles.dot} />
          Stop
        </li>
        <li>
          <span className={styles.ring} />
          Interchange
        </li>
      </ul>

      {check('facilities', 'Facilities')}
      <ul className={styles.keys}>
        <li>
          <span className={styles.glyph} data-kind="hospital">
            H
          </span>
          Hospital
        </li>
        <li>
          <span className={styles.glyph} data-kind="school">
            S
          </span>
          School
        </li>
        <li>
          <span className={styles.glyph} data-kind="fire">
            F
          </span>
          Fire station
        </li>
      </ul>

      {check('labels', 'District names')}
    </section>
  )
}
