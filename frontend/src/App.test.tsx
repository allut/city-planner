import { EditorView } from '@codemirror/view'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, fireEvent, render as rtlRender, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import type { ReactElement } from 'react'
import { beforeAll, describe, expect, it, vi } from 'vitest'
import App from './App'
import { engineInfo, tinyAnalysis, tinyRuleCheck, tinyRules, tinyWorld } from './test/fixtures'

beforeAll(() => {
  // jsdom has no layout: give the map frame a size so it renders.
  globalThis.ResizeObserver = class {
    private readonly cb: ResizeObserverCallback
    constructor(cb: ResizeObserverCallback) {
      this.cb = cb
    }
    observe(target: Element) {
      this.cb([{ target, contentRect: { width: 800, height: 600 } } as ResizeObserverEntry], this as never)
    }
    unobserve() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver
})

function render(ui: ReactElement) {
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  return rtlRender(<QueryClientProvider client={client}>{ui}</QueryClientProvider>)
}

function mockApi() {
  return vi.spyOn(globalThis, 'fetch').mockImplementation(async (input, init) => {
    const url = new URL(String(input), 'http://test')
    const seed = Number(url.searchParams.get('seed'))
    let body: unknown
    if (url.pathname === '/api/engine/info') body = engineInfo
    else if (url.pathname === '/api/analysis') body = tinyAnalysis(seed)
    else if (url.pathname === '/api/rules/default') body = { source: tinyRules, synthetic: true }
    else if (url.pathname === '/api/rules/check') {
      const request = JSON.parse(String(init?.body)) as { seed: number; source: string }
      body = tinyRuleCheck(request.source, request.seed)
    } else body = tinyWorld(seed)
    return new Response(JSON.stringify(body), { status: 200 })
  })
}

/** The CodeMirror view behind the rule editor. */
function ruleEditor(): EditorView {
  const dom = screen.getByTestId('rule-editor').querySelector('.cm-editor')
  const view = dom instanceof HTMLElement ? EditorView.findFromDOM(dom) : null
  if (!view) throw new Error('rule editor not mounted')
  return view
}

describe('App', () => {
  it('marks the world as synthetic before and after it loads', async () => {
    mockApi()
    render(<App />)
    expect(screen.getByText('Synthetic world')).toBeInTheDocument()
    await screen.findByTestId('world-map')
    expect(screen.getByText('Synthetic world')).toBeInTheDocument()
  })

  it('draws every zone and shows the engine’s figures', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    expect(map.querySelectorAll('[data-kind="zone"]')).toHaveLength(2)
    expect(map.querySelectorAll('[data-kind="line"]')).toHaveLength(1)
    const figures = screen.getByRole('region', { name: 'Figures' })
    expect(within(figures).getByText('1,200')).toBeInTheDocument()
    expect(screen.getByTestId('fingerprint')).toHaveTextContent(/^2a/)
  })

  it('describes what the pointer is over', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    const zone = map.querySelector('[data-kind="zone"][data-id="0"]')
    if (!zone) throw new Error('zone not drawn')
    fireEvent.pointerMove(zone)
    const details = screen.getByRole('region', { name: 'Details' })
    expect(within(details).getByText('Quillhaven West')).toBeInTheDocument()
    expect(within(details).getByText('Residential zone')).toBeInTheDocument()
  })

  it('hides a layer when its legend box is unticked', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    await userEvent.click(screen.getByRole('checkbox', { name: 'Transit' }))
    expect(map.querySelectorAll('[data-kind="line"]')).toHaveLength(0)
  })

  it('requests a new world for a new seed and size', async () => {
    const fetchSpy = mockApi()
    render(<App />)
    await screen.findByTestId('world-map')
    const seed = screen.getByLabelText('Seed')
    await userEvent.clear(seed)
    await userEvent.type(seed, '7')
    await userEvent.selectOptions(screen.getByLabelText('Size'), 'small')
    await userEvent.click(screen.getByRole('button', { name: 'Generate' }))
    expect(await screen.findByTestId('fingerprint')).toHaveTextContent(/^07/)
    expect(fetchSpy).toHaveBeenCalledWith('/api/world?seed=7&size=small', expect.anything())
  })

  it('rejects seeds above the maximum', async () => {
    mockApi()
    render(<App />)
    await screen.findByTestId('world-map')
    const seed = screen.getByLabelText('Seed')
    await userEvent.clear(seed)
    await userEvent.type(seed, '9007199254740992')
    expect(screen.getByRole('button', { name: 'Generate' })).toBeDisabled()
  })

  it('colours zones by time to the nearest facility, hatching those over 15 minutes', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    await screen.findByRole('region', { name: 'Peak hour' })
    await userEvent.click(screen.getByRole('radio', { name: 'Time to the nearest facility' }))
    const zone = (id: number) => map.querySelector(`[data-kind="zone"][data-id="${id}"]`)
    // 7.2 minutes on foot: second class. The hospital's own zone: first class.
    expect(zone(0)).toHaveAttribute('fill', 'var(--seq-2)')
    expect(zone(1)).toHaveAttribute('fill', 'var(--seq-1)')
    expect(map.querySelectorAll('[fill="url(#hatch)"]')).toHaveLength(0)
    expect(screen.getByText('Minutes to the nearest hospital, on foot')).toBeInTheDocument()

    await userEvent.selectOptions(screen.getByLabelText('Facility'), 'school')
    expect(zone(0)).toHaveAttribute('fill', 'var(--seq-none)')
    expect(map.querySelectorAll('[fill="url(#hatch)"]')).toHaveLength(2)
  })

  it('colours roads by peak-hour load', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    await screen.findByRole('region', { name: 'Peak hour' })
    await userEvent.click(screen.getByRole('radio', { name: 'Peak-hour traffic' }))
    const road = map.querySelector('[data-kind="road"][data-id="3"] line')
    expect(road).toHaveAttribute('stroke', 'var(--seq-5)') // 95% of capacity
  })

  it('shows the peak-hour model and per-zone access in the inspector', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    const peak = await screen.findByRole('region', { name: 'Peak hour' })
    expect(within(peak).getByText('264 per hour')).toBeInTheDocument()
    expect(within(peak).getByText('61%, 133 vehicles')).toBeInTheDocument()
    const zone = map.querySelector('[data-kind="zone"][data-id="0"]')
    if (!zone) throw new Error('zone not drawn')
    fireEvent.pointerMove(zone)
    const details = screen.getByRole('region', { name: 'Details' })
    expect(within(details).getByText('foot 7.2 min, car 0.7 min, transit 4.0 min')).toBeInTheDocument()
  })

  it('ignores figures computed for a different world', async () => {
    vi.spyOn(globalThis, 'fetch').mockImplementation(async (input) => {
      const url = new URL(String(input), 'http://test')
      const body =
        url.pathname === '/api/engine/info'
          ? engineInfo
          : url.pathname === '/api/analysis'
            ? { ...tinyAnalysis(), world: 'f'.repeat(32) }
            : url.pathname === '/api/rules/default'
              ? { source: tinyRules, synthetic: true }
              : url.pathname === '/api/rules/check'
                ? tinyRuleCheck(tinyRules)
                : tinyWorld()
      return new Response(JSON.stringify(body), { status: 200 })
    })
    render(<App />)
    await screen.findByTestId('world-map')
    await userEvent.click(screen.getByRole('radio', { name: 'Peak-hour traffic' }))
    expect(screen.getByText('Computing…')).toBeInTheDocument()
    expect(screen.queryByRole('region', { name: 'Peak hour' })).not.toBeInTheDocument()
  })

  it('checks the default rules and says which fail', async () => {
    mockApi()
    render(<App />)
    const results = await screen.findByRole('list', { name: 'Rule results' })
    await waitFor(() => expect(screen.getByText('1 of 2 rules pass. 1 hard rule fails.')).toBeInTheDocument())
    const pass = within(results).getByRole('button', { name: /Every home within 15 minutes/ })
    expect(pass).toHaveTextContent('Passes')
    expect(pass).toHaveTextContent('All 1 zones comply')
    const fail = within(results).getByRole('button', { name: /road_load/ })
    expect(fail).toHaveTextContent('Fails')
    expect(fail).toHaveTextContent('1 of 4 roads break it')
  })

  it('marks a failing rule’s roads on the map and shows them on request', async () => {
    mockApi()
    render(<App />)
    const map = await screen.findByTestId('world-map')
    const results = await screen.findByRole('list', { name: 'Rule results' })
    const fail = await within(results).findByRole('button', { name: /road_load/ })
    await userEvent.click(fail)
    expect(fail).toHaveAttribute('aria-pressed', 'true')
    expect(map.querySelectorAll('[data-testid="rule-marks"] polyline')).toHaveLength(2) // casing + mark
    const failure = within(results).getByRole('button', { name: /Orrin Lane, segment 3/ })
    expect(failure).toHaveTextContent('570 (limit 540)')
    await userEvent.click(failure)
    const details = screen.getByRole('region', { name: 'Details' })
    expect(within(details).getByText(/^Local street segment/)).toBeInTheDocument()

    await userEvent.click(fail)
    expect(map.querySelector('[data-testid="rule-marks"]')).toBeNull()
  })

  it('checks edits and shows the engine’s errors inline', async () => {
    const fetchSpy = mockApi()
    render(<App />)
    await screen.findByRole('list', { name: 'Rule results' })
    const editor = ruleEditor()
    const at = editor.state.doc.toString().indexOf('hospital within')
    act(() => editor.dispatch({ changes: { from: at, to: at + 'hospital'.length, insert: 'hospitl' } }))
    await waitFor(() =>
      expect(fetchSpy).toHaveBeenCalledWith(
        '/api/rules/check',
        expect.objectContaining({ body: expect.stringContaining('hospitl') }),
      ),
    )
    await waitFor(() => expect(screen.getByText(/1 problem in the rule file/)).toBeInTheDocument())
    await waitFor(() => expect(document.querySelector('.cm-lintRange-error')).not.toBeNull())
  })

  it('folds the rules panel away', async () => {
    mockApi()
    render(<App />)
    await screen.findByRole('list', { name: 'Rule results' })
    await userEvent.click(screen.getByRole('button', { name: 'Hide rules' }))
    expect(screen.queryByTestId('rule-editor')).toBeNull()
    expect(screen.getByRole('button', { name: 'Show rules' })).toHaveAttribute('aria-expanded', 'false')
  })

  it('explains when the engine is unreachable', async () => {
    vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 502 }))
    render(<App />)
    expect(await screen.findByRole('alert')).toHaveTextContent('Start the backend on port 8000')
  })
})
