// Display helpers that mirror the engine's own `Display` impls
// (cp-core time.rs and money.rs), so the UI and the engine's logs agree.

import type { Credits, TravelTime } from './api/generated/engine-types'

const UNREACHABLE = 0xffff_ffff

/** "7.5s", "42s", "15m 05s" or "unreachable". */
export function formatTravelTime(ds: TravelTime): string {
  if (ds === UNREACHABLE) return 'unreachable'
  const totalSeconds = Math.floor(ds / 10)
  const minutes = Math.floor(totalSeconds / 60)
  const seconds = totalSeconds % 60
  const tenths = ds % 10
  if (minutes === 0) return tenths === 0 ? `${seconds}s` : `${seconds}.${tenths}s`
  return `${minutes}m ${String(seconds).padStart(2, '0')}s`
}

/** "1,250,000 cr". Grouping is fixed, not locale-dependent. */
export function formatCredits(amount: Credits): string {
  const digits = Math.abs(amount).toString()
  const grouped = digits.replace(/\B(?=(\d{3})+(?!\d))/g, ',')
  return `${amount < 0 ? '-' : ''}${grouped} cr`
}
