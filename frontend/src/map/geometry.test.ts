import { describe, expect, it } from 'vitest'
import { formatDistance, niceScaleLength, pointsAttr, viewForBounds, zoomAt } from './geometry'

describe('geometry', () => {
  it('flips y for SVG', () => {
    expect(pointsAttr([{ x: 1, y: 2 }, { x: -3, y: -4 }])).toBe('1,-2 -3,4')
  })

  it('frames bounds with a margin', () => {
    const v = viewForBounds({ min: { x: 0, y: 0 }, max: { x: 100, y: 50 } }, 0.1)
    expect(v).toEqual({ x: -10, y: -60, w: 120, h: 70 })
  })

  it('zooms about a fixed point', () => {
    const v = zoomAt({ x: 0, y: 0, w: 100, h: 100 }, 0.5, 50, 50)
    expect(v).toEqual({ x: 25, y: 25, w: 50, h: 50 })
  })

  it('picks round scale-bar lengths', () => {
    expect(niceScaleLength(730)).toBe(500)
    expect(niceScaleLength(1999)).toBe(1000)
    expect(niceScaleLength(2000)).toBe(2000)
    expect(formatDistance(500)).toBe('500 m')
    expect(formatDistance(2000)).toBe('2 km')
  })
})
