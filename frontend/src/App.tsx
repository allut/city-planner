import { keepPreviousData, useQuery } from '@tanstack/react-query'
import { useMemo, useState } from 'react'
import styles from './App.module.css'
import { checkRules, getAnalysis, getDefaultRules, getEngineInfo, getWorld } from './api/client'
import type { EntityRef, WorldSize } from './api/generated/engine-types'
import { Figures } from './components/Figures'
import { Inspector } from './components/Inspector'
import { Legend } from './components/Legend'
import { OverlayPicker } from './components/OverlayPicker'
import { PeakHour } from './components/PeakHour'
import { TitleBlock } from './components/TitleBlock'
import type { Overlay } from './map/overlay'
import { type Layers, WorldMap } from './map/WorldMap'
import { type Selection, buildIndex, sameSelection } from './map/selection'
import { RulesPanel } from './rules/RulesPanel'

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
  const [overlay, setOverlay] = useState<Overlay>({ kind: 'land_use' })
  const [edited, setEdited] = useState<string | null>(null)
  const [selectedRule, setSelectedRule] = useState<string | null>(null)
  const [rulesOpen, setRulesOpen] = useState(true)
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

  // Derived state comes separately, so the map draws before it is computed.
  const analysisQuery = useQuery({
    queryKey: ['analysis', params.seed, params.size],
    queryFn: ({ signal }) => getAnalysis(params.seed, params.size, signal),
    staleTime: Infinity,
  })

  const defaultRules = useQuery({
    queryKey: ['rules-default'],
    queryFn: ({ signal }) => getDefaultRules(signal),
    staleTime: Infinity,
  })
  const source = edited ?? defaultRules.data?.source ?? null
  const rulesQuery = useQuery({
    queryKey: ['rules', params.seed, params.size, source],
    queryFn: async ({ signal }) => ({
      source: source ?? '',
      result: await checkRules(params.seed, params.size, source ?? '', signal),
    }),
    enabled: source !== null,
    staleTime: Infinity,
    placeholderData: keepPreviousData,
  })

  const generated = world.data
  // Only ever paint a world with its own figures.
  const analysis =
    analysisQuery.data && generated && analysisQuery.data.world === generated.fingerprint ? analysisQuery.data : null
  const analysisStatus = analysis ? 'ready' : analysisQuery.isError ? 'failed' : 'loading'

  // A check belongs to one world; after a new world it waits for its own.
  const ruleCheck =
    rulesQuery.data && generated && rulesQuery.data.result.world === generated.fingerprint ? rulesQuery.data : null
  const rulesStatus = rulesQuery.isError ? 'failed' : rulesQuery.isFetching ? 'checking' : 'ready'
  const marked = useMemo(
    () => ruleCheck?.result.reports.find((r) => r.name === selectedRule)?.failing.map((f) => f.entity) ?? null,
    [ruleCheck, selectedRule],
  )

  const pickEntity = (entity: EntityRef) => {
    if (!generated) return
    // The map selects interchanges through their stops.
    const selection: Selection | null =
      entity.kind === 'hub'
        ? (() => {
            const stop = generated.world.hubs[entity.id]?.stops[0]
            return stop === undefined ? null : { kind: 'stop', id: stop }
          })()
        : { kind: entity.kind, id: entity.id }
    setHovered(null)
    setPinned(selection)
  }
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
          <>
            <div className={styles.map}>
              <WorldMap
                generated={generated}
                layers={layers}
                overlay={overlay}
                analysis={analysis}
                marked={marked}
                active={hovered ?? pinned}
                onHover={setHovered}
                onPick={pick}
              />
            </div>
            {defaultRules.data && (
              <RulesPanel
                world={generated.world}
                initialSource={defaultRules.data.source}
                check={ruleCheck}
                status={rulesStatus}
                selected={selectedRule}
                onSourceChange={setEdited}
                onSelectRule={setSelectedRule}
                onPickEntity={pickEntity}
                open={rulesOpen}
                onToggle={() => setRulesOpen((o) => !o)}
              />
            )}
          </>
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
            <OverlayPicker overlay={overlay} onChange={setOverlay} status={analysisStatus} />
            <Inspector
              analysis={analysis}
              generated={generated}
              index={index}
              selection={hovered ?? pinned}
              pinned={!hovered && pinned !== null}
            />
            <Legend layers={layers} onChange={setLayers} />
            {analysis && <PeakHour analysis={analysis} />}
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
