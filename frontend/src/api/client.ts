import type { DeterminismProbe, EngineInfo } from './generated/engine-types'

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
