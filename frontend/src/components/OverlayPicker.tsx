import type { FacilityKind, Mode } from '../api/generated/engine-types'
import {
  ACCESS_BREAKS_MIN,
  ACCESS_TARGET_MIN,
  FACILITY_NAME,
  LOAD_BREAKS,
  MODE_NAME,
  type Overlay,
  RAMP,
  classLabels,
} from '../map/overlay'
import styles from './Sidebar.module.css'

interface Props {
  overlay: Overlay
  onChange: (overlay: Overlay) => void
  /** 'ready', or why the engine's figures are not there yet. */
  status: 'ready' | 'loading' | 'failed'
}

const CHOICES: { kind: Overlay['kind']; label: string }[] = [
  { kind: 'land_use', label: 'Land use' },
  { kind: 'access', label: 'Time to the nearest facility' },
  { kind: 'traffic', label: 'Peak-hour traffic' },
  { kind: 'transit', label: 'Peak-hour transit riders' },
]

const FACILITIES: FacilityKind[] = ['hospital', 'school', 'fire_station', 'park']
const MODES: Mode[] = ['walk', 'car', 'transit']

const percent = (v: number) => `${Math.round(v * 100)}`

/** Chooses what the map colours, and explains the colours in use. */
export function OverlayPicker({ overlay, onChange, status }: Props) {
  const access = overlay.kind === 'access' ? overlay : { facility: 'hospital' as const, mode: 'walk' as const }
  const choose = (kind: Overlay['kind']) =>
    onChange(kind === 'access' ? { kind, facility: access.facility, mode: access.mode } : { kind })

  return (
    <section className={styles.section} aria-labelledby="overlay-title">
      <h2 id="overlay-title" className={styles.heading}>
        Map shows
      </h2>
      <div role="radiogroup" aria-labelledby="overlay-title" className={styles.choices}>
        {CHOICES.map(({ kind, label }) => (
          <label key={kind} className={styles.toggle}>
            <input
              type="radio"
              name="overlay"
              checked={overlay.kind === kind}
              onChange={() => choose(kind)}
            />
            {label}
          </label>
        ))}
      </div>

      {overlay.kind === 'access' && (
        <div className={styles.pair}>
          <label>
            Facility
            <select
              value={overlay.facility}
              onChange={(e) => onChange({ ...overlay, facility: e.target.value as FacilityKind })}
            >
              {FACILITIES.map((f) => (
                <option key={f} value={f}>
                  {FACILITY_NAME[f]}
                </option>
              ))}
            </select>
          </label>
          <label>
            Travel
            <select value={overlay.mode} onChange={(e) => onChange({ ...overlay, mode: e.target.value as Mode })}>
              {MODES.map((m) => (
                <option key={m} value={m}>
                  {MODE_NAME[m]}
                </option>
              ))}
            </select>
          </label>
        </div>
      )}

      {overlay.kind !== 'land_use' && status === 'loading' && <p className={styles.empty}>Computing…</p>}
      {overlay.kind !== 'land_use' && status === 'failed' && (
        <p role="alert" className={styles.empty}>
          The engine could not compute this world’s figures. The map keeps its plain colours.
        </p>
      )}
      {overlay.kind !== 'land_use' && status === 'ready' && <ScaleKey overlay={overlay} />}
    </section>
  )
}

function ScaleKey({ overlay }: { overlay: Overlay }) {
  let caption: string
  let labels: string[]
  if (overlay.kind === 'access') {
    caption = `Minutes to the nearest ${FACILITY_NAME[overlay.facility].toLowerCase()}, ${MODE_NAME[overlay.mode].toLowerCase()}`
    labels = classLabels(ACCESS_BREAKS_MIN, String, ' min')
  } else if (overlay.kind === 'traffic') {
    caption = 'Vehicles in the peak hour, as a share of road capacity (busier direction)'
    labels = classLabels(LOAD_BREAKS, percent, '%')
  } else {
    caption = 'Riders on board in the peak hour, as a share of what the line carries'
    labels = classLabels(LOAD_BREAKS, percent, '%')
  }
  return (
    <figure className={styles.scaleKey}>
      <figcaption>{caption}</figcaption>
      <ul className={styles.keys}>
        {labels.map((label, i) => (
          <li key={label}>
            <span className={styles.swatch} style={{ background: RAMP[i] }} />
            {label}
          </li>
        ))}
        {overlay.kind === 'access' && (
          <li className={styles.wide}>
            <span className={`${styles.swatch} ${styles.hatched}`} />
            Over {ACCESS_TARGET_MIN} min, or none reachable
          </li>
        )}
      </ul>
    </figure>
  )
}
