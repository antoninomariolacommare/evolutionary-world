import { useEffect, useState, type FormEvent } from 'react'
import ArchiveObserver from './ArchiveObserver'
import type { CatalogWorld } from './observer-bridge'
import { useUIStore } from '../state/store'

const it = navigator.language.startsWith('it')
const copy = {
  title: it ? 'Mondi' : 'Worlds',
  name: it ? 'Nome del mondo' : 'World name',
  create: it ? 'Crea mondo' : 'Create world',
  refresh: it ? 'Aggiorna' : 'Refresh',
  import: it ? 'Apri archivio esistente' : 'Open existing archive',
  empty: it ? 'Crea un mondo per iniziare a osservarlo.' : 'Create a world to start observing.',
  open: it ? 'Apri' : 'Open',
  resume: it ? 'Riprendi' : 'Resume',
  conclude: it ? 'Concludi' : 'Conclude',
  cancel: it ? 'Annulla' : 'Cancel',
  confirm: it ? 'Concludi definitivamente' : 'Conclude permanently',
  confirmText: it
    ? 'Il mondo smetterà di evolvere. La sua cronologia rimarrà consultabile.'
    : 'The world stops evolving. Its history remains readable.',
  incompatible: it
    ? 'Motore precedente. L’archivio è consultabile. Per usare il motore attuale, crea un nuovo mondo.'
    : 'Earlier engine. History is still readable. Create a new world to use the current engine.',
  active: it ? 'Attivo' : 'Active',
  suspended: it ? 'Sospeso' : 'Suspended',
  concluded: it ? 'Concluso' : 'Concluded',
  loading: it ? 'Operazione in corso…' : 'Working…',
  back: it ? 'Torna ai mondi' : 'Back to worlds',
  unavailable: it ? 'Archivio non disponibile' : 'Archive unavailable',
}

export default function ArchiveDesktop() {
  const api = window.saeculaObserver!
  const [managed, setManaged] = useState<boolean>()
  const [opened, setOpened] = useState<{ id: string; name: string }>()
  const [worlds, setWorlds] = useState<CatalogWorld[]>([])
  const [name, setName] = useState('')
  const [seed, setSeed] = useState('42')
  const [confirm, setConfirm] = useState<CatalogWorld>()
  const [busy, setBusy] = useState(true)
  const [error, setError] = useState('')

  function report(error: unknown) {
    setError(String(error).replace(/^Error: Error invoking remote method '[^']+': Error: /, ''))
  }

  useEffect(() => {
    window.dispatchEvent(new Event('thb-world-ready'))
    void api
      .catalogMode()
      .then(async (mode) => {
        setManaged(mode)
        if (mode) setWorlds(await api.listWorlds())
      })
      .catch(report)
      .finally(() => setBusy(false))
  }, [api])

  async function act(run: () => Promise<void>) {
    setBusy(true)
    setError('')
    try {
      await run()
    } catch (error) {
      report(error)
    } finally {
      setBusy(false)
    }
  }

  function create(event: FormEvent) {
    event.preventDefault()
    void act(async () => {
      const id = await api.createWorld(name, seed)
      useUIStore.getState().selectOrg(null)
      setOpened({ id, name: name.trim() })
      setName('')
    })
  }

  if (managed === false) return <ArchiveObserver />
  if (opened)
    return (
      <ArchiveObserver
        key={opened.id}
        name={opened.name}
        back={{
          label: copy.back,
          run: () =>
            void act(async () => {
              await api.closeWorld()
              setOpened(undefined)
              setWorlds(await api.listWorlds())
            }),
        }}
      />
    )

  return (
    <div className="saecula-observer">
      <header className="saecula-observer-header">
        <h1>Saecula</h1>
      </header>
      <main className="saecula-catalog">
        <div className="saecula-catalog-heading">
          <h2>{copy.title}</h2>
          <div className="saecula-catalog-actions">
            <button
              disabled={busy}
              onClick={() =>
                void act(async () => {
                  await api.importWorld()
                  setWorlds(await api.listWorlds())
                })
              }
            >
              {copy.import}
            </button>
            <button disabled={busy} onClick={() => void act(async () => setWorlds(await api.listWorlds()))}>
              {copy.refresh}
            </button>
          </div>
        </div>
        <form onSubmit={create}>
          <label>
            {copy.name}
            <input required maxLength={80} value={name} onChange={(event) => setName(event.target.value)} />
          </label>
          <label>
            Seed
            <input
              required
              inputMode="numeric"
              pattern="[0-9]{1,20}"
              value={seed}
              onChange={(event) => setSeed(event.target.value)}
            />
          </label>
          <button disabled={busy}>{copy.create}</button>
        </form>
        {busy && <p role="status">{copy.loading}</p>}
        {error && (
          <p role="alert" className="saecula-observer-error">
            {error}
          </p>
        )}
        {!busy && worlds.length === 0 && <p>{copy.empty}</p>}
        <ul className="saecula-worlds">
          {worlds.map((world) => {
            const state = world.status?.state
            const stateName =
              state === 'ACTIVE'
                ? copy.active
                : state === 'SUSPENDED'
                  ? copy.suspended
                  : state === 'CONCLUDED'
                    ? copy.concluded
                    : copy.unavailable
            const open = (resume: boolean) =>
              void act(async () => {
                await api.openWorld(world.id, resume)
                useUIStore.getState().selectOrg(null)
                setOpened({ id: world.id, name: world.name })
              })
            return (
              <li key={world.id}>
                <div>
                  <h3>{world.name}</h3>
                  <p>
                    {stateName} · Seed {world.seed} {world.status && ` · Tick ${world.status.durable_tick}`}
                  </p>
                </div>
                {world.problem && <p>{world.problem}</p>}
                {world.status && !world.status.engine_matches && state !== 'CONCLUDED' && (
                  <p>{copy.incompatible}</p>
                )}
                <div className="saecula-catalog-actions">
                  <button disabled={busy || !state} onClick={() => open(false)}>
                    {copy.open}
                  </button>
                  {state === 'SUSPENDED' && world.status?.engine_matches && (
                    <button disabled={busy} onClick={() => open(true)}>
                      {copy.resume}
                    </button>
                  )}
                  {state && state !== 'CONCLUDED' && (
                    <button disabled={busy} onClick={() => setConfirm(world)}>
                      {copy.conclude}
                    </button>
                  )}
                </div>
                {confirm?.id === world.id && (
                  <div role="group" aria-label={copy.confirm}>
                    <p>{copy.confirmText}</p>
                    <div className="saecula-catalog-actions">
                      <button disabled={busy} onClick={() => setConfirm(undefined)}>
                        {copy.cancel}
                      </button>
                      <button
                        disabled={busy}
                        onClick={() =>
                          void act(async () => {
                            await api.concludeWorld(world.id)
                            setConfirm(undefined)
                            setWorlds(await api.listWorlds())
                          })
                        }
                      >
                        {copy.confirm}
                      </button>
                    </div>
                  </div>
                )}
              </li>
            )
          })}
        </ul>
      </main>
    </div>
  )
}
