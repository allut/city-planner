import type { EntityRef, RuleCheck, RuleReport, Subject, World } from '../api/generated/engine-types'
import { RuleEditor } from './RuleEditor'
import styles from './Rules.module.css'

interface Props {
  world: World
  /** The rule file the editor starts with. */
  initialSource: string
  /** The latest check, and the source it was run on. */
  check: { source: string; result: RuleCheck } | null
  status: 'ready' | 'checking' | 'failed'
  selected: string | null
  onSourceChange: (source: string) => void
  onSelectRule: (name: string | null) => void
  onPickEntity: (entity: EntityRef) => void
  open: boolean
  onToggle: () => void
}

const NOUN: Record<Subject, string> = {
  zones: 'zones',
  roads: 'roads',
  hubs: 'interchanges',
  lines: 'lines',
  stops: 'stops',
  facilities: 'facilities',
  residents: 'residents',
  jobs: 'jobs',
}

const n = (v: number) => v.toLocaleString('en-US')
const MAX_LISTED = 40

type Status = 'pass' | 'fail' | 'penalty'

function statusOf(report: RuleReport): Status {
  if (report.passed) return 'pass'
  return report.soft ? 'penalty' : 'fail'
}

const STATUS_LABEL: Record<Status, string> = { pass: 'Passes', fail: 'Fails', penalty: 'Penalty' }
const STATUS_GLYPH: Record<Status, string> = { pass: '✓', fail: '✕', penalty: '!' }

function detail(report: RuleReport): string {
  const noun = NOUN[report.subject]
  if (report.share) {
    const { met, total, required_percent } = report.share
    const percent = total === 0 ? 100 : Math.floor((met / total) * 1000) / 10
    return `${percent}% of ${noun} (needs ${required_percent}%)`
  }
  if (report.failing.length === 0) return `All ${n(report.checked)} ${noun} comply`
  return `${n(report.failing.length)} of ${n(report.checked)} ${noun} break it`
}

function summarize(result: RuleCheck): string {
  const { rules, passing, hard_failing, soft_failing } = result.summary
  if (rules === 0) return 'No rules to check yet.'
  const parts = [`${passing} of ${rules} ${rules === 1 ? 'rule passes' : 'rules pass'}.`]
  if (hard_failing > 0) parts.push(`${hard_failing} ${hard_failing === 1 ? 'hard rule fails' : 'hard rules fail'}.`)
  if (soft_failing > 0)
    parts.push(`${soft_failing} ${soft_failing === 1 ? 'soft rule adds' : 'soft rules add'} a penalty.`)
  return parts.join(' ')
}

function entityName(world: World, entity: EntityRef): string {
  const id = entity.id
  switch (entity.kind) {
    case 'zone':
      return world.zones[id]?.name ?? `Zone ${id}`
    case 'road': {
      const road = world.roads[id]
      return road ? `${world.streets[road.street]?.name ?? 'Road'}, segment ${id}` : `Road ${id}`
    }
    case 'hub':
      return world.hubs[id]?.name ?? `Interchange ${id}`
    case 'line':
      return world.lines[id]?.name ?? `Line ${id}`
    case 'stop':
      return world.stops[id]?.name ?? `Stop ${id}`
    case 'facility':
      return world.facilities[id]?.name ?? `Facility ${id}`
  }
}

function formatValue(value: number | null | undefined, unit: string | null | undefined): string {
  if (value == null) return 'none reachable'
  const rounded = Math.abs(value) >= 100 ? n(Math.round(value)) : String(Math.round(value * 10) / 10)
  return unit ? `${rounded} ${unit}` : rounded
}

function FailureList({ world, report, onPick }: { world: World; report: RuleReport; onPick: (e: EntityRef) => void }) {
  if (report.failing.length === 0) return null
  const shown = report.failing.slice(0, MAX_LISTED)
  return (
    <div className={styles.failures}>
      {report.observed_label && <p className={styles.measure}>{report.observed_label}</p>}
      <ul>
        {shown.map((f) => (
          <li key={`${f.entity.kind}-${f.entity.id}`}>
            <button type="button" onClick={() => onPick(f.entity)}>
              <span className={styles.entity}>{entityName(world, f.entity)}</span>
              {(f.observed !== undefined || f.limit != null) && report.observed_label && (
                <span className={styles.value}>
                  {formatValue(f.observed, report.unit)}
                  {f.limit != null && <> (limit {formatValue(f.limit, report.unit)})</>}
                </span>
              )}
            </button>
          </li>
        ))}
      </ul>
      {report.failing.length > MAX_LISTED && (
        <p className={styles.more}>
          And {n(report.failing.length - MAX_LISTED)} more, all marked on the map.
        </p>
      )}
    </div>
  )
}

/** The rule file, its problems, and what each rule finds in the world. */
export function RulesPanel(props: Props) {
  const { world, check, status, selected, open } = props
  const result = check?.result ?? null
  return (
    <section className={styles.panel} aria-labelledby="rules-title" data-open={open}>
      <header className={styles.header}>
        <h2 id="rules-title">Zoning rules</h2>
        <p className={styles.summary} aria-live="polite">
          {status === 'failed'
            ? 'The engine could not check the rules. Edit them to try again.'
            : result
              ? summarize(result)
              : 'Checking…'}
          {result && result.diagnostics.length > 0 && (
            <>
              {' '}
              {result.diagnostics.length} {result.diagnostics.length === 1 ? 'problem' : 'problems'} in the
              rule file.
            </>
          )}
        </p>
        <button type="button" className={styles.toggle} onClick={props.onToggle} aria-expanded={open}>
          {open ? 'Hide rules' : 'Show rules'}
        </button>
      </header>

      {open && (
        <div className={styles.body}>
          <RuleEditor
            initial={props.initialSource}
            onChange={props.onSourceChange}
            diagnostics={check ? { source: check.source, items: check.result.diagnostics } : null}
          />
          <ol className={styles.reports} aria-label="Rule results">
            {result?.reports.map((report) => {
              const s = statusOf(report)
              const isSelected = selected === report.name
              return (
                <li key={report.name} data-status={s}>
                  <button
                    type="button"
                    className={styles.report}
                    aria-pressed={isSelected}
                    onClick={() => props.onSelectRule(isSelected ? null : report.name)}
                  >
                    <span className={styles.status} data-status={s}>
                      <span aria-hidden="true">{STATUS_GLYPH[s]}</span>
                      {STATUS_LABEL[s]}
                    </span>
                    <span className={styles.ruleName}>
                      {report.title ?? report.name}
                      {report.soft && <span className={styles.soft}> (soft, weight {report.weight})</span>}
                    </span>
                    <span className={styles.detail}>{detail(report)}</span>
                  </button>
                  {isSelected && <FailureList world={world} report={report} onPick={props.onPickEntity} />}
                </li>
              )
            })}
          </ol>
        </div>
      )}
    </section>
  )
}
