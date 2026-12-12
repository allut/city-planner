import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render as rtlRender, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import App from './App'
import type { DeterminismProbe, EngineInfo } from './api/generated/engine-types'

function render(ui: React.ReactElement) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return rtlRender(<QueryClientProvider client={client}>{ui}</QueryClientProvider>)
}

const info: EngineInfo = {
  name: 'cityplanner-engine',
  version: '0.1.0',
  synthetic: true,
  max_seed: 2 ** 53 - 1,
}

function probe(seed: number, fingerprint: string): DeterminismProbe {
  return {
    seed,
    synthetic: true,
    travel_times: [9050],
    costs: [1_250_000],
    order: [1, 0],
    fingerprint,
  }
}

function mockApi(probes: DeterminismProbe[]) {
  const queue = [...probes]
  return vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
    const url = String(input)
    const body = url.startsWith('/api/engine/info') ? info : queue.shift()
    return new Response(JSON.stringify(body), { status: 200 })
  })
}

describe('App', () => {
  it('always shows the synthetic-world badge', async () => {
    mockApi([probe(42, 'a'.repeat(32))])
    render(<App />)
    expect(screen.getByText('Synthetic world')).toBeInTheDocument()
    expect(await screen.findByText(/cityplanner-engine/)).toBeInTheDocument()
  })

  it('renders probe values with engine formatting', async () => {
    mockApi([probe(42, 'a'.repeat(32))])
    render(<App />)
    expect(await screen.findByText('15m 05s')).toBeInTheDocument()
    expect(screen.getByText('1,250,000 cr')).toBeInTheDocument()
    expect(screen.getByTestId('fingerprint')).toHaveTextContent('a'.repeat(32))
  })

  it('confirms an identical rerun', async () => {
    mockApi([probe(42, 'a'.repeat(32)), probe(42, 'a'.repeat(32))])
    render(<App />)
    await userEvent.click(await screen.findByRole('button', { name: 'Run seed 42 again' }))
    expect(await screen.findByRole('status')).toHaveTextContent('Identical fingerprint')
  })

  it('flags a mismatched rerun', async () => {
    mockApi([probe(42, 'a'.repeat(32)), probe(42, 'b'.repeat(32))])
    render(<App />)
    await userEvent.click(await screen.findByRole('button', { name: 'Run seed 42 again' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('Mismatch')
  })

  it('rejects seeds above the maximum', async () => {
    mockApi([probe(42, 'a'.repeat(32))])
    render(<App />)
    const input = await screen.findByLabelText('Seed')
    await userEvent.clear(input)
    await userEvent.type(input, '9007199254740992')
    expect(screen.getByRole('button', { name: 'Run' })).toBeDisabled()
  })

  it('explains when the engine is unreachable', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 502 }))
    render(<App />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Engine unreachable')
  })
})
