import type { Analysis, DeterminismProbe, EngineInfo, GeneratedWorld, WorldSize } from './generated/engine-types'

export class ApiError extends Error {
  readonly status: number

  constructor(status: number, message: string) {
    super(message)
    this.name = 'ApiError'
    this.status = status
  }
}

async function getJson<T>(path: string, signal?: AbortSignal): Promise<T> {
  const response = await fetch(path, { signal, headers: { Accept: 'application/json' } })
  if (!response.ok) {
    throw new ApiError(response.status, `${path} answered ${response.status}`)
  }
  return (await response.json()) as T
}

export function getEngineInfo(signal?: AbortSignal): Promise<EngineInfo> {
  return getJson('/api/engine/info', signal)
}

export function getProbe(seed: number, signal?: AbortSignal): Promise<DeterminismProbe> {
  return getJson(`/api/engine/probe?seed=${encodeURIComponent(seed)}`, signal)
}

export function getWorld(seed: number, size: WorldSize, signal?: AbortSignal): Promise<GeneratedWorld> {
  const query = new URLSearchParams({ seed: String(seed), size })
  return getJson(`/api/world?${query}`, signal)
}

export function getAnalysis(seed: number, size: WorldSize, signal?: AbortSignal): Promise<Analysis> {
  const query = new URLSearchParams({ seed: String(seed), size })
  return getJson(`/api/analysis?${query}`, signal)
}
