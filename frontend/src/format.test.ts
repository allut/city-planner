import { describe, expect, it } from 'vitest'
import { formatCredits, formatTravelTime } from './format'

// Same cases as the Rust Display tests in cp-core.
describe('formatTravelTime', () => {
  it('matches the engine', () => {
    expect(formatTravelTime(75)).toBe('7.5s')
    expect(formatTravelTime(420)).toBe('42s')
    expect(formatTravelTime(9050)).toBe('15m 05s')
    expect(formatTravelTime(0xffff_ffff)).toBe('unreachable')
  })
})

describe('formatCredits', () => {
  it('matches the engine', () => {
    expect(formatCredits(0)).toBe('0 cr')
    expect(formatCredits(999)).toBe('999 cr')
    expect(formatCredits(1_250_000)).toBe('1,250,000 cr')
    expect(formatCredits(-4_500)).toBe('-4,500 cr')
  })
})
