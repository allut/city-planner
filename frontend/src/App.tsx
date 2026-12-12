import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useMemo, useState } from 'react'
import styles from './App.module.css'
import { getEngineInfo, getWorld } from './api/client'
import type { WorldSize } from './api/generated/engine-types'
import { Figures } from './components/Figures'
import { Inspector } from './components/Inspector'
import { Legend } from './components/Legend'
import { TitleBlock } from './components/TitleBlock'
import { type Layers, WorldMap } from './map/WorldMap'
import { type Selection, buildIndex, sameSelection } from './map/selection'

const DEFAULT_LAYERS: Layers = {
  zones: true,
  roads: true,
  transit: true,
  facilities: true,
  labels: true,
}

export default function App() {
  const [params, setParams] = useState<{ seed: number; size: WorldSize }>({ seed: 42, size: 'reference' })
  const [layers, setLayers] = useState(DEFAULT_LAYERS)
  const [hovered, setHovered] = useState<Selection | null>(null)
  const [pinned, setPinned] = useState<Selection | null>(null)

  const info = useQuery({
    queryKey: ['engine-info'],
    queryFn: ({ signal }) => getEngineInfo(signal),
    staleTime: Infinity,
  })
  const world = useQuery({
    queryKey: ['world', params.seed, params.size],
    queryFn: ({ signal }) => getWorld(params.seed, params.size, signal),
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  })

  const generated = world.data
  const index = useMemo(() => (generated ? buildIndex(generated) : null), [generated])

  const generate = (seed: number, size: WorldSize) => {
    setHovered(null)
    setPinned(null)
    setParams({ seed, size })
  }
  const pick = (selection: Selection | null) =>
    setPinned((current) => (sameSelection(current, selection) ? null : selection))

  const error = info.error ?? world.error

  return (
    <div className={styles.layout}>
      <main className={styles.mapArea}>
        {generated ? (
          <WorldMap
            generated={generated}
            layers={layers}
            active={hovered ?? pinned}
            onHover={setHovered}
            onPick={pick}
          />
        ) : (
          <div className={styles.placeholder}>
            <span className={styles.stamp}>Synthetic world</span>
            {error ? (
              <p role="alert">
                The engine did not answer ({error.message}). Start the backend on port 8000, then reload.
              </p>
            ) : (
              <p>Drawing Nimbrook…</p>
            )}
          </div>
        )}
      </main>

      <aside className={styles.sidebar}>
        <TitleBlock
          seed={params.seed}
          size={params.size}
          maxSeed={info.data?.max_seed ?? 2 ** 53 - 1}
          generated={generated}
          loading={world.isFetching}
          onGenerate={generate}
        />
        {generated && error && (
          <p role="alert" className={styles.inlineError}>
            The engine did not answer ({error.message}). Showing the last world drawn.
          </p>
        )}
        {generated && index && (
          <>
            <Inspector
              generated={generated}
              index={index}
              selection={hovered ?? pinned}
              pinned={!hovered && pinned !== null}
            />
            <Legend layers={layers} onChange={setLayers} />
            <Figures stats={generated.stats} />
          </>
        )}
        {info.data && (
          <p className={styles.colophon}>
            Engine {info.data.name} {info.data.version}. Costs, when they appear, are in credits (cr), a
            made-up unit.
          </p>
        )}
      </aside>
    </div>
  )
}
