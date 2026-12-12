import { type FormEvent, useState } from 'react'
import type { GeneratedWorld, WorldSize } from '../api/generated/engine-types'
import styles from './TitleBlock.module.css'

interface Props {
  seed: number
  size: WorldSize
  maxSeed: number
  generated: GeneratedWorld | undefined
  loading: boolean
  onGenerate: (seed: number, size: WorldSize) => void
}

/** The drawing's title block: which world this is, and how to draw another. */
export function TitleBlock({ seed, size, maxSeed, generated, loading, onGenerate }: Props) {
  const [seedText, setSeedText] = useState(String(seed))
  const [sizeChoice, setSizeChoice] = useState<WorldSize>(size)

  const parsed = /^\d+$/.test(seedText) ? Number(seedText) : Number.NaN
  const valid = Number.isSafeInteger(parsed) && parsed <= maxSeed

  const submit = (event: FormEvent) => {
    event.preventDefault()
    if (valid) onGenerate(parsed, sizeChoice)
  }

  const meta = generated?.world.meta

  return (
    <section className={styles.block} aria-label="World">
      <h1 className={styles.city}>Nimbrook</h1>
      <p className={styles.tagline}>A fictional city, generated from a seed.</p>

      <form className={styles.form} onSubmit={submit}>
        <label htmlFor="seed">Seed</label>
        <input
          id="seed"
          inputMode="numeric"
          autoComplete="off"
          value={seedText}
          onChange={(e) => setSeedText(e.target.value.trim())}
          aria-invalid={!valid}
          aria-describedby="seed-hint"
        />
        <label htmlFor="size">Size</label>
        <select id="size" value={sizeChoice} onChange={(e) => setSizeChoice(e.target.value as WorldSize)}>
          <option value="small">Small</option>
          <option value="reference">Reference</option>
        </select>
        <button type="submit" disabled={!valid || loading}>
          {loading ? 'Generating…' : 'Generate'}
        </button>
        {!valid && (
          <p id="seed-hint" className={styles.hint}>
            Use a whole number from 0 to {maxSeed.toLocaleString('en-US')}.
          </p>
        )}
      </form>

      {meta && generated && (
        <dl className={styles.meta}>
          <dt>Drawn</dt>
          <dd>
            Seed {meta.seed}, {meta.size === 'reference' ? 'reference' : 'small'} size
          </dd>
          <dt>Generator</dt>
          <dd>Version {meta.generator_version}</dd>
          <dt>Fingerprint</dt>
          <dd>
            <code data-testid="fingerprint" title="The same seed and size always give this fingerprint, on any machine.">
              {generated.fingerprint}
            </code>
          </dd>
        </dl>
      )}
    </section>
  )
}
