import {
  type KeyboardEvent,
  type PointerEvent,
  memo,
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
} from 'react'
import type { Analysis, EntityRef, GeneratedWorld, LineLoad, RoadLoad, World } from '../api/generated/engine-types'
import {
  type View,
  formatDistance,
  niceScaleLength,
  pointsAttr,
  toSvg,
  viewForBounds,
  zoomAt,
} from './geometry'
import {
  ACCESS_BREAKS_MIN,
  ACCESS_TARGET_MIN,
  LOAD_BREAKS,
  type Overlay,
  RAMP,
  accessMinutes,
  classOf,
  lineSegments,
} from './overlay'
import { LAND_USE_FILL, ROAD_STYLE, lineColour } from './palette'
import { type Selection, selectionFromElement } from './selection'
import styles from './WorldMap.module.css'

export interface Layers {
  zones: boolean
  roads: boolean
  transit: boolean
  facilities: boolean
  labels: boolean
}

interface Props {
  generated: GeneratedWorld
  layers: Layers
  overlay: Overlay
  /** Derived state for this world, once it has arrived. */
  analysis: Analysis | null
  /** Things that break the selected rule, marked on top of everything else. */
  marked: EntityRef[] | null
  active: Selection | null
  onHover: (selection: Selection | null) => void
  onPick: (selection: Selection | null) => void
}

interface Size {
  w: number
  h: number
}

/** Fits the world into a viewport of the given pixel size, keeping its aspect. */
function fitView(world: World, size: Size): View {
  const base = viewForBounds(world.meta.bounds)
  const aspect = size.h / size.w
  const w = Math.max(base.w, base.h / aspect)
  const h = w * aspect
  return { x: base.x + (base.w - w) / 2, y: base.y + (base.h - h) / 2, w, h }
}

const ZOOM_STEP = 1.4
const CLICK_SLOP_PX = 4

export function WorldMap({ generated, layers, overlay, analysis, marked, active, onHover, onPick }: Props) {
  const { world } = generated
  const frameRef = useRef<HTMLDivElement>(null)
  const svgRef = useRef<SVGSVGElement>(null)
  const [size, setSize] = useState<Size | null>(null)
  const [view, setView] = useState<View | null>(null)
  const drag = useRef<{ x: number; y: number; view: View; moved: boolean } | null>(null)

  // Track the frame's pixel size; refit when the world changes.
  useLayoutEffect(() => {
    const frame = frameRef.current
    if (!frame) return
    const observer = new ResizeObserver(([entry]) => {
      if (!entry) return
      const { width, height } = entry.contentRect
      if (width > 0 && height > 0) setSize({ w: width, h: height })
    })
    observer.observe(frame)
    return () => observer.disconnect()
  }, [])

  const [fittedFor, setFittedFor] = useState<{ world: World; size: Size } | null>(null)
  if (size && (fittedFor?.world !== world || fittedFor.size !== size)) {
    // Keep the current centre and zoom on resize; refit on a new world.
    setFittedFor({ world, size })
    if (view && fittedFor?.world === world) {
      const w = view.w * (size.w / fittedFor.size.w)
      const h = w * (size.h / size.w)
      setView({ x: view.x + (view.w - w) / 2, y: view.y + (view.h - h) / 2, w, h })
    } else {
      setView(fitView(world, size))
    }
  }

  const mpp = view && size ? view.w / size.w : 1 // metres per pixel

  // What each layer shows under the current overlay. Without an analysis yet,
  // the measured layer stays in its plain drawing style.
  const zoneStyle = useMemo(() => zoneFills(world, overlay, analysis), [world, overlay, analysis])
  const roadLoads = overlay.kind === 'traffic' ? (analysis?.derived.roads ?? null) : null
  const lineLoads = overlay.kind === 'transit' ? (analysis?.derived.lines ?? null) : null

  const toWorld = useCallback(
    (clientX: number, clientY: number): [number, number] | null => {
      const svg = svgRef.current
      if (!svg || !view || !size) return null
      const rect = svg.getBoundingClientRect()
      return [view.x + (clientX - rect.left) * mpp, view.y + (clientY - rect.top) * mpp]
    },
    [view, size, mpp],
  )

  // Wheel zoom needs a non-passive listener to stop the page scrolling.
  useEffect(() => {
    const svg = svgRef.current
    if (!svg) return
    const onWheel = (event: WheelEvent) => {
      event.preventDefault()
      const at = toWorld(event.clientX, event.clientY)
      if (!at) return
      const factor = Math.exp(event.deltaY * 0.0015)
      setView((v) => (v ? zoomAt(v, factor, at[0], at[1]) : v))
    }
    svg.addEventListener('wheel', onWheel, { passive: false })
    return () => svg.removeEventListener('wheel', onWheel)
  }, [toWorld])

  const zoomCentre = (factor: number) =>
    setView((v) => (v ? zoomAt(v, factor, v.x + v.w / 2, v.y + v.h / 2) : v))
  const pan = (fx: number, fy: number) =>
    setView((v) => (v ? { ...v, x: v.x + v.w * fx, y: v.y + v.h * fy } : v))
  const reset = () => size && setView(fitView(world, size))

  const onPointerDown = (event: PointerEvent<SVGSVGElement>) => {
    if (!view || event.button !== 0) return
    drag.current = { x: event.clientX, y: event.clientY, view, moved: false }
  }

  const onPointerMove = (event: PointerEvent<SVGSVGElement>) => {
    const d = drag.current
    if (d) {
      const dx = event.clientX - d.x
      const dy = event.clientY - d.y
      if (!d.moved && Math.hypot(dx, dy) > CLICK_SLOP_PX) {
        d.moved = true
        event.currentTarget.setPointerCapture(event.pointerId)
      }
      if (d.moved) {
        setView({ ...d.view, x: d.view.x - dx * mpp, y: d.view.y - dy * mpp })
        return
      }
    }
    onHover(selectionFromElement(event.target as Element))
  }

  const onPointerUp = (event: PointerEvent<SVGSVGElement>) => {
    const d = drag.current
    drag.current = null
    if (d && !d.moved) onPick(selectionFromElement(event.target as Element))
  }

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const actions: Record<string, () => void> = {
      ArrowLeft: () => pan(-0.1, 0),
      ArrowRight: () => pan(0.1, 0),
      ArrowUp: () => pan(0, -0.1),
      ArrowDown: () => pan(0, 0.1),
      '+': () => zoomCentre(1 / ZOOM_STEP),
      '=': () => zoomCentre(1 / ZOOM_STEP),
      '-': () => zoomCentre(ZOOM_STEP),
      '0': reset,
      Escape: () => onPick(null),
    }
    const action = actions[event.key]
    if (action) {
      event.preventDefault()
      action()
    }
  }

  const scaleM = niceScaleLength(110 * mpp)

  return (
    <div
      ref={frameRef}
      className={styles.frame}
      tabIndex={0}
      role="application"
      aria-label={`Map of ${world.meta.city}. Arrow keys pan, plus and minus zoom, 0 resets, Escape clears the selection.`}
      onKeyDown={onKeyDown}
    >
      {view && (
        <svg
          ref={svgRef}
          className={styles.svg}
          viewBox={`${view.x} ${view.y} ${view.w} ${view.h}`}
          onPointerDown={onPointerDown}
          onPointerMove={onPointerMove}
          onPointerUp={onPointerUp}
          onPointerLeave={() => onHover(null)}
          data-testid="world-map"
        >
          <defs>
            <pattern id="hatch" patternUnits="userSpaceOnUse" width={60} height={60} patternTransform="rotate(45)">
              <line x1={0} y1={0} x2={0} y2={60} stroke="var(--hatch)" strokeWidth={16} strokeOpacity={0.55} />
            </pattern>
          </defs>
          {layers.zones && <ZoneLayer world={world} fills={zoneStyle.fills} hatched={zoneStyle.hatched} />}
          {layers.roads && <RoadLayer world={world} loads={roadLoads} muted={overlay.kind !== 'land_use' && !roadLoads} />}
          {layers.transit && <TransitLayer world={world} loads={lineLoads} muted={overlay.kind === 'traffic'} />}
          {/* Labels sit under stops and facilities so they never hide a marker. */}
          {layers.labels && <LabelLayer world={world} mpp={mpp} />}
          {layers.transit && <StopLayer world={world} mpp={mpp} />}
          {layers.facilities && <FacilityLayer world={world} mpp={mpp} />}
          {marked && <Marks world={world} marked={marked} mpp={mpp} />}
          <Highlight world={world} active={active} mpp={mpp} />
        </svg>
      )}

      <div className={styles.stamp} title="Nimbrook and everything in it is generated. No real places, people or costs.">
        Synthetic world
      </div>

      <svg className={styles.north} viewBox="-12 -16 24 32" aria-label="North is up" role="img">
        <path d="M0 -14 L7 8 L0 3 L-7 8 Z" />
        <text x="0" y="16" textAnchor="middle">
          N
        </text>
      </svg>

      {scaleM > 0 && (
        <div className={styles.scale} aria-label={`Scale bar: ${formatDistance(scaleM)}`}>
          <div className={styles.scaleBar} style={{ width: `${scaleM / mpp}px` }} />
          <span>{formatDistance(scaleM)}</span>
        </div>
      )}

      <div className={styles.zoom}>
        <button type="button" onClick={() => zoomCentre(1 / ZOOM_STEP)} aria-label="Zoom in">
          +
        </button>
        <button type="button" onClick={() => zoomCentre(ZOOM_STEP)} aria-label="Zoom out">
          −
        </button>
        <button type="button" onClick={reset}>
          Fit
        </button>
      </div>
    </div>
  )
}

interface ZoneStyle {
  fills: string[]
  /** Zones that miss the access target (or cannot reach the facility at all). */
  hatched: boolean[]
}

function zoneFills(world: World, overlay: Overlay, analysis: Analysis | null): ZoneStyle {
  const hatched = world.zones.map(() => false)
  if (overlay.kind === 'land_use' || !analysis) {
    return { fills: world.zones.map((z) => LAND_USE_FILL[z.land_use]), hatched }
  }
  if (overlay.kind !== 'access') {
    return { fills: world.zones.map(() => 'var(--muted-zone)'), hatched }
  }
  const minutes = accessMinutes(analysis, overlay.facility, overlay.mode)
  const fills = world.zones.map((z) => {
    const m = minutes[z.id]
    if (m == null) {
      hatched[z.id] = true
      return 'var(--seq-none)'
    }
    hatched[z.id] = m > ACCESS_TARGET_MIN
    return RAMP[classOf(m, ACCESS_BREAKS_MIN)] ?? 'var(--seq-none)'
  })
  return { fills, hatched }
}

const ZoneLayer = memo(function ZoneLayer({ world, fills, hatched }: { world: World } & ZoneStyle) {
  return (
    <g>
      {world.zones.map((z) => (
        <polygon
          key={z.id}
          points={pointsAttr(z.outline)}
          fill={fills[z.id]}
          stroke="var(--zone-edge)"
          strokeWidth={1.5}
          vectorEffect="non-scaling-stroke"
          data-kind="zone"
          data-id={z.id}
        />
      ))}
      {/* The hatch is a second cue next to colour: it marks zones over the target. */}
      <g pointerEvents="none">
        {world.zones.map((z) =>
          hatched[z.id] ? <polygon key={z.id} points={pointsAttr(z.outline)} fill="url(#hatch)" /> : null,
        )}
      </g>
    </g>
  )
})

/** Stroke width per load class: busier roads draw heavier as well as darker. */
const LOAD_WIDTH = [0.8, 1.3, 2, 2.8, 3.8, 5]

interface RoadLayerProps {
  world: World
  /** Peak-hour loads, when the traffic overlay is on. */
  loads: RoadLoad[] | null
  /** Draw quietly, so another overlay stands out. */
  muted: boolean
}

const RoadLayer = memo(function RoadLayer({ world, loads, muted }: RoadLayerProps) {
  const order = { local: 0, collector: 1, arterial: 2 } as const
  const vc = (id: number) => loads?.[id]?.volume_capacity ?? 0
  const roads = [...world.roads].sort((a, b) =>
    loads ? vc(a.id) - vc(b.id) : order[a.class] - order[b.class],
  )
  return (
    <g strokeLinecap="round">
      {roads.map((r) => {
        const [x1, y1] = toSvg(world.nodes[r.a]?.pos ?? { x: 0, y: 0 })
        const [x2, y2] = toSvg(world.nodes[r.b]?.pos ?? { x: 0, y: 0 })
        let style = ROAD_STYLE[r.class]
        if (loads) {
          const c = classOf(vc(r.id), LOAD_BREAKS)
          style = { stroke: RAMP[c] ?? 'var(--muted-road)', width: LOAD_WIDTH[c] ?? 1 }
        } else if (muted) {
          style = { stroke: 'var(--muted-road)', width: style.width * 0.7 }
        }
        return (
          <g key={r.id} data-kind="road" data-id={r.id}>
            <line
              x1={x1}
              y1={y1}
              x2={x2}
              y2={y2}
              stroke={style.stroke}
              strokeWidth={style.width}
              vectorEffect="non-scaling-stroke"
            />
            <line
              x1={x1}
              y1={y1}
              x2={x2}
              y2={y2}
              className={styles.hit}
              strokeWidth={9}
              vectorEffect="non-scaling-stroke"
            />
          </g>
        )
      })}
    </g>
  )
})

function pathPoints(world: World, nodes: number[]): string {
  return pointsAttr(nodes.map((n) => world.nodes[n]?.pos ?? { x: 0, y: 0 }))
}

interface TransitLayerProps {
  world: World
  /** Rider loads, when the transit overlay is on: each stop-to-stop segment is classed. */
  loads: LineLoad[] | null
  muted: boolean
}

const TransitLayer = memo(function TransitLayer({ world, loads, muted }: TransitLayerProps) {
  if (loads) {
    return (
      <g fill="none" strokeLinejoin="round" strokeLinecap="round">
        {world.lines.map((line) => {
          const load = loads[line.id]
          const segments = lineSegments(world, line)
          return (
            <g key={line.id} data-kind="line" data-id={line.id}>
              <polyline
                points={pathPoints(world, line.path)}
                stroke="var(--film)"
                strokeWidth={9}
                vectorEffect="non-scaling-stroke"
              />
              {segments.map((nodes, i) => {
                const ratio = load ? (load.segment_loads[i] ?? 0) / load.capacity_pph : 0
                const c = classOf(ratio, LOAD_BREAKS)
                return (
                  <polyline
                    key={i}
                    points={pathPoints(world, nodes)}
                    stroke={RAMP[c]}
                    strokeWidth={(LOAD_WIDTH[c] ?? 1) + 1.5}
                    strokeDasharray={line.mode === 'bus' ? '7 3' : undefined}
                    vectorEffect="non-scaling-stroke"
                  />
                )
              })}
            </g>
          )
        })}
      </g>
    )
  }
  return (
    <g fill="none" strokeLinejoin="round" strokeLinecap="round" opacity={muted ? 0.35 : 1}>
      {world.lines.map((line) => {
        const width = line.mode === 'tram' ? 5 : 3
        const points = pathPoints(world, line.path)
        return (
          <g key={line.id} data-kind="line" data-id={line.id}>
            <polyline
              points={points}
              stroke="var(--film)"
              strokeWidth={width + 3}
              vectorEffect="non-scaling-stroke"
            />
            <polyline
              points={points}
              stroke={lineColour(line.id)}
              strokeWidth={width}
              strokeDasharray={line.mode === 'bus' ? '7 3' : undefined}
              vectorEffect="non-scaling-stroke"
            />
          </g>
        )
      })}
    </g>
  )
})

function StopLayer({ world, mpp }: { world: World; mpp: number }) {
  const hubStops = new Set(world.hubs.flatMap((h) => h.stops))
  return (
    <g>
      {world.stops.map((s) => {
        const [cx, cy] = toSvg(world.nodes[s.node]?.pos ?? { x: 0, y: 0 })
        const hub = hubStops.has(s.id)
        return (
          <circle
            key={s.id}
            cx={cx}
            cy={cy}
            r={(hub ? 6 : 3.2) * mpp}
            fill="var(--sheet)"
            stroke="var(--ink)"
            strokeWidth={hub ? 2.4 : 1.4}
            vectorEffect="non-scaling-stroke"
            data-kind="stop"
            data-id={s.id}
          />
        )
      })}
    </g>
  )
}

const FACILITY_GLYPH = { hospital: 'H', school: 'S', fire_station: 'F' } as const

/**
 * Screen-space slot of each facility marker within its zone, so two facilities
 * in one zone sit side by side instead of on top of each other.
 */
function facilitySlots(world: World): Map<number, number> {
  const used = new Map<number, number>()
  const slots = new Map<number, number>()
  for (const f of world.facilities) {
    if (f.kind === 'park') continue
    const slot = used.get(f.zone) ?? 0
    used.set(f.zone, slot + 1)
    slots.set(f.id, slot)
  }
  return slots
}

/** Marker centre in SVG units: right of and above the zone's access point. */
function facilityCentre(world: World, slots: Map<number, number>, id: number, mpp: number) {
  const f = world.facilities[id]
  const zone = f && world.zones[f.zone]
  if (!zone) return null
  const [x, y] = toSvg(zone.centroid)
  const slot = slots.get(id) ?? 0
  return { cx: x + (14 + 19 * slot) * mpp, cy: y - 14 * mpp }
}

function FacilityLayer({ world, mpp }: { world: World; mpp: number }) {
  const slots = useMemo(() => facilitySlots(world), [world])
  const r = 8 * mpp
  return (
    <g>
      {world.facilities.map((f) => {
        if (f.kind === 'park') return null
        const at = facilityCentre(world, slots, f.id, mpp)
        if (!at) return null
        return (
          <g key={f.id} data-kind="facility" data-id={f.id} className={styles[f.kind]}>
            <circle cx={at.cx} cy={at.cy} r={r} strokeWidth={1.5} vectorEffect="non-scaling-stroke" />
            <text x={at.cx} y={at.cy} fontSize={10 * mpp} dy="0.36em" textAnchor="middle">
              {FACILITY_GLYPH[f.kind]}
            </text>
          </g>
        )
      })}
    </g>
  )
}

function LabelLayer({ world, mpp }: { world: World; mpp: number }) {
  return (
    <g className={styles.labels} fontSize={14 * mpp} strokeWidth={4 * mpp}>
      {world.districts.map((d) => {
        const [x, y] = toSvg(d.center)
        return (
          <text key={d.id} x={x} y={y} textAnchor="middle">
            {d.name}
          </text>
        )
      })}
    </g>
  )
}

/**
 * Rule failures: a critical-red outline on a pale casing, so the mark shows
 * on any land-use or overlay colour. Never hit-tested: the map underneath
 * still answers the pointer.
 */
type MarkShape =
  | { key: string; el: 'polygon' | 'polyline'; points: string; width: number }
  | { key: string; el: 'circle'; cx: number; cy: number; r: number; width: number }

function Marks({ world, marked, mpp }: { world: World; marked: EntityRef[]; mpp: number }) {
  const slots = useMemo(() => facilitySlots(world), [world])
  const shapes = marked.flatMap((m): MarkShape[] => {
    const key = `${m.kind}-${m.id}`
    switch (m.kind) {
      case 'zone': {
        const z = world.zones[m.id]
        return z ? [{ key, el: 'polygon', points: pointsAttr(z.outline), width: 2.5 }] : []
      }
      case 'road': {
        const r = world.roads[m.id]
        return r ? [{ key, el: 'polyline', points: pathPoints(world, [r.a, r.b]), width: 4 }] : []
      }
      case 'line': {
        const l = world.lines[m.id]
        return l ? [{ key, el: 'polyline', points: pathPoints(world, l.path), width: 5 }] : []
      }
      case 'stop':
      case 'hub': {
        const stops = m.kind === 'stop' ? [m.id] : (world.hubs[m.id]?.stops ?? [])
        return stops.flatMap((id) => {
          const s = world.stops[id]
          if (!s) return []
          const [cx, cy] = toSvg(world.nodes[s.node]?.pos ?? { x: 0, y: 0 })
          return [{ key: `${key}-${id}`, el: 'circle', cx, cy, r: 10 * mpp, width: 2.5 }]
        })
      }
      case 'facility': {
        const f = world.facilities[m.id]
        const z = f && world.zones[f.zone]
        if (!f || !z) return []
        if (f.kind === 'park') return [{ key, el: 'polygon', points: pointsAttr(z.outline), width: 2.5 }]
        const at = facilityCentre(world, slots, f.id, mpp)
        return at ? [{ key, el: 'circle', cx: at.cx, cy: at.cy, r: 11 * mpp, width: 2.5 }] : []
      }
    }
  })
  const draw = (casing: boolean) =>
    shapes.map((s) => {
      const props = {
        fill: 'none',
        stroke: casing ? 'var(--sheet)' : 'var(--status-critical)',
        strokeWidth: casing ? s.width + 3 : s.width,
        strokeLinejoin: 'round' as const,
        strokeLinecap: 'round' as const,
        vectorEffect: 'non-scaling-stroke' as const,
      }
      if (s.el === 'circle') return <circle key={s.key} {...props} cx={s.cx} cy={s.cy} r={s.r} />
      if (s.el === 'polygon') return <polygon key={s.key} {...props} points={s.points} />
      return <polyline key={s.key} {...props} points={s.points} />
    })
  return (
    <g pointerEvents="none" data-testid="rule-marks">
      <g>{draw(true)}</g>
      <g>{draw(false)}</g>
    </g>
  )
}

function Highlight({ world, active, mpp }: { world: World; active: Selection | null; mpp: number }) {
  if (!active) return null
  const common = {
    className: styles.highlight,
    vectorEffect: 'non-scaling-stroke' as const,
    fill: 'none',
  }
  switch (active.kind) {
    case 'zone': {
      const z = world.zones[active.id]
      return z ? <polygon points={pointsAttr(z.outline)} strokeWidth={3} {...common} /> : null
    }
    case 'road': {
      const r = world.roads[active.id]
      if (!r) return null
      return <polyline points={pathPoints(world, [r.a, r.b])} strokeWidth={6} {...common} />
    }
    case 'line': {
      const l = world.lines[active.id]
      return l ? <polyline points={pathPoints(world, l.path)} strokeWidth={8} {...common} /> : null
    }
    case 'stop': {
      const s = world.stops[active.id]
      if (!s) return null
      const [cx, cy] = toSvg(world.nodes[s.node]?.pos ?? { x: 0, y: 0 })
      return <circle cx={cx} cy={cy} r={11 * mpp} strokeWidth={3} {...common} />
    }
    case 'facility': {
      const f = world.facilities[active.id]
      const z = f && world.zones[f.zone]
      if (!z) return null
      if (f.kind === 'park') return <polygon points={pointsAttr(z.outline)} strokeWidth={3} {...common} />
      const at = facilityCentre(world, facilitySlots(world), f.id, mpp)
      return at ? <circle cx={at.cx} cy={at.cy} r={12 * mpp} strokeWidth={3} {...common} /> : null
    }
  }
}
