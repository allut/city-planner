import { describe, expect, it } from 'vitest'
import { tinyAnalysis, tinyWorld } from '../test/fixtures'
import { ACCESS_BREAKS_MIN, accessMinutes, classLabels, classOf, lineSegments } from './overlay'

describe('overlay helpers', () => {
  it('puts values into classes with inclusive upper edges', () => {
    expect(classOf(0, ACCESS_BREAKS_MIN)).toBe(0)
    expect(classOf(5, ACCESS_BREAKS_MIN)).toBe(0)
    expect(classOf(5.01, ACCESS_BREAKS_MIN)).toBe(1)
    expect(classOf(15, ACCESS_BREAKS_MIN)).toBe(2)
    expect(classOf(99, ACCESS_BREAKS_MIN)).toBe(5)
  })

  it('labels classes in plain words', () => {
    expect(classLabels([5, 10], String, ' min')).toEqual(['Up to 5 min', '5–10 min', 'Over 10 min'])
  })

  it('converts engine times to minutes and keeps unreachable apart', () => {
    expect(accessMinutes(tinyAnalysis(), 'hospital', 'walk')).toEqual([7.2, 0])
    expect(accessMinutes(tinyAnalysis(), 'school', 'walk')).toEqual([null, null])
  })

  it('cuts a line path at its stops', () => {
    const { world } = tinyWorld()
    const line = { ...world.lines[0]!, path: [0, 1, 2], stops: [0, 1] }
    expect(lineSegments(world, line)).toEqual([[0, 1, 2]])
    const withMiddle = {
      ...world,
      stops: [...world.stops, { id: 2, name: 'Middle', node: 1 }],
    }
    expect(lineSegments(withMiddle, { ...line, stops: [0, 2, 1] })).toEqual([
      [0, 1],
      [1, 2],
    ])
  })
})
