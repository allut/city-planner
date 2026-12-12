import { useMutation, useQuery } from '@tanstack/react-query'
import { type FormEvent, useState } from 'react'
import { getProbe } from '../api/client'
import { formatCredits, formatTravelTime } from '../format'
import styles from './ProbePanel.module.css'

const DEFAULT_SEED = 42

interface Props {
  maxSeed: number
}

/** Runs the engine's determinism probe and lets the user confirm a rerun is identical. */
export function ProbePanel({ maxSeed }: Props) {
  const [seedText, setSeedText] = useState(String(DEFAULT_SEED))
  const [seed, setSeed] = useState(DEFAULT_SEED)

  const parsedSeed = /^\d+$/.test(seedText) ? Number(seedText) : Number.NaN
  const seedValid = Number.isSafeInteger(parsedSeed) && parsedSeed <= maxSeed

  const probeQuery = useQuery({
    queryKey: ['probe', seed],
    queryFn: ({ signal }) => getProbe(seed, signal),
    staleTime: Infinity,
  })
  // A rerun deliberately bypasses the cache: it asks the engine again.
  const rerun = useMutation({ mutationFn: (s: number) => getProbe(s) })

  const probe = probeQuery.data
  const rerunForThisSeed = rerun.variables === seed ? rerun : null
  const repeatedFingerprint = rerunForThisSeed?.data?.fingerprint
  const error = probeQuery.error ?? rerunForThisSeed?.error ?? null
  const busy = probeQuery.isFetching || rerun.isPending

  const onSubmit = (event: FormEvent) => {
    event.preventDefault()
    if (seedValid) setSeed(parsedSeed)
  }

  return (
    <section className={styles.panel} aria-labelledby="probe-title">
      <h2 id="probe-title" className={styles.title}>
        Determinism probe
      </h2>
      <p className={styles.lede}>
        The engine draws sample trip times and costs from a seed. The same seed must give the same
        values, and the same fingerprint, every time and on every machine.
      </p>

      <form className={styles.form} onSubmit={onSubmit}>
        <label htmlFor="seed">Seed</label>
        <input
          id="seed"
          inputMode="numeric"
          value={seedText}
          onChange={(e) => setSeedText(e.target.value.trim())}
          aria-invalid={!seedValid}
          aria-describedby="seed-hint"
        />
        <button type="submit" disabled={!seedValid || busy}>
          Run
        </button>
        <span id="seed-hint" className={seedValid ? styles.hint : styles.hintBad}>
          A whole number from 0 to {maxSeed.toLocaleString('en-US')}
        </span>
      </form>

      {error && (
        <p role="alert" className={styles.error}>
          {error.message}
        </p>
      )}

      {probe && (
        <>
          <dl className={styles.result}>
            <dt>Trip times</dt>
            <dd>{probe.travel_times.map(formatTravelTime).join(' · ')}</dd>
            <dt>Costs</dt>
            <dd>{probe.costs.map(formatCredits).join(' · ')}</dd>
            <dt>Shuffle</dt>
            <dd>{probe.order.join(' ')}</dd>
            <dt>Fingerprint</dt>
            <dd>
              <code data-testid="fingerprint">{probe.fingerprint}</code>
            </dd>
          </dl>

          <div className={styles.repeat}>
            <button type="button" onClick={() => rerun.mutate(probe.seed)} disabled={busy}>
              Run seed {probe.seed} again
            </button>
            {repeatedFingerprint !== undefined && repeatedFingerprint === probe.fingerprint && (
              <span className={styles.ok} role="status">
                ✓ Identical fingerprint
              </span>
            )}
            {repeatedFingerprint !== undefined && repeatedFingerprint !== probe.fingerprint && (
              <span className={styles.error} role="alert">
                ✗ Mismatch: got {repeatedFingerprint}
              </span>
            )}
          </div>
        </>
      )}
    </section>
  )
}
