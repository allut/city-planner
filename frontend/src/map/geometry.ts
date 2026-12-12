import type { Bounds, Point } from '../api/generated/engine-types'

/** An SVG viewBox in screen orientation (y grows downward). */
export interface View {
  x: number
  y: number
  w: number
  h: number
}

/** World y grows north; SVG y grows down. */
export function toSvg(p: Point): [number, number] {
  return [p.x, -p.y]
}

export function pointsAttr(points: Point[]): string {
  return points.map((p) => toSvg(p).join(',')).join(' ')
}

/** The whole world plus a margin, in SVG coordinates. */
export function viewForBounds(b: Bounds, marginFraction = 0.04): View {
  const w = b.max.x - b.min.x
  const h = b.max.y - b.min.y
  const m = Math.max(w, h) * marginFraction
  return { x: b.min.x - m, y: -b.max.y - m, w: w + 2 * m, h: h + 2 * m }
}

/** Zooms by `factor` (<1 zooms in) keeping the SVG point (cx, cy) fixed. */
export function zoomAt(view: View, factor: number, cx: number, cy: number): View {
  return {
    x: cx - (cx - view.x) * factor,
    y: cy - (cy - view.y) * factor,
    w: view.w * factor,
    h: view.h * factor,
  }
}

/** The longest round distance (1, 2 or 5 × 10^n metres) not exceeding `maxMetres`. */
export function niceScaleLength(maxMetres: number): number {
  if (maxMetres <= 0) return 0
  const exp = Math.floor(Math.log10(maxMetres))
  for (const step of [5, 2, 1]) {
    const v = step * 10 ** exp
    if (v <= maxMetres) return v
  }
  return 10 ** exp
}

export function formatDistance(m: number): string {
  return m >= 1000 ? `${m / 1000} km` : `${m} m`
}
