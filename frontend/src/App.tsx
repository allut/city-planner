import { useQuery } from '@tanstack/react-query'
import styles from './App.module.css'
import { getEngineInfo } from './api/client'
import { ProbePanel } from './components/ProbePanel'
import { SyntheticBadge } from './components/SyntheticBadge'

export default function App() {
  const info = useQuery({
    queryKey: ['engine-info'],
    queryFn: ({ signal }) => getEngineInfo(signal),
    staleTime: Infinity,
  })

  return (
    <div className={styles.page}>
      <header className={styles.header}>
        <div>
          <h1 className={styles.title}>Nimbrook Planner</h1>
          <p className={styles.subtitle}>An engine for a fictional city that never stops growing.</p>
        </div>
        <SyntheticBadge />
      </header>

      <main className={styles.main}>
        <section className={styles.status} aria-label="Engine status">
          {info.isPending && <p>Connecting to the engine…</p>}
          {info.isError && (
            <p role="alert" className={styles.error}>
              Engine unreachable: {info.error.message}. Is the backend running on port 8000?
            </p>
          )}
          {info.isSuccess && (
            <p>
              Connected to <code>{info.data.name}</code> v{info.data.version}.
            </p>
          )}
        </section>

        {info.isSuccess && <ProbePanel maxSeed={info.data.max_seed} />}
      </main>

      <footer className={styles.footer}>
        Every name, place, number and cost in this app is generated. None describe a real city or
        person. Costs are in credits (cr), a made-up unit.
      </footer>
    </div>
  )
}
