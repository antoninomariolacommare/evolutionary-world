import { useEffect, useRef, useState } from 'react'
import { AtlasControls, type AtlasPanel } from './AtlasControls'
import { StatsModal } from '../ui/modals/StatsModal'
import { CivStatsModal } from '../ui/modals/CivStatsModal'
import { LanguageModal } from '../ui/modals/LanguageModal'
import { OrgSearchModal } from '../ui/modals/OrgSearchModal'
import { WorldView } from '../game/render/WorldView'
import type { WorldState } from '../shared/types'
import { mergeFrame, type MergeCaches } from '../simulation/merge'
import { loadBinaryFrameDecoder, parseWorldFrame } from '../simulation/wire'
import { useWorldStore } from '../state/worldStore'
import { useUIStore } from '../state/store'
import type { ArchiveRuntime, ArchiveStatus, CensusRecord } from './observer-bridge'
import { ArchivePersonView } from './ArchivePersonView'
import { CommunityView } from './CommunityView'
import './archive-observer.css'

const it = navigator.language.startsWith('it')
const label = {
  preview: it ? 'Anteprima di sviluppo' : 'Development preview',
  states: it
    ? { ACTIVE: 'Attivo', SUSPENDED: 'Sospeso', CONCLUDED: 'Concluso' }
    : { ACTIVE: 'Active', SUSPENDED: 'Suspended', CONCLUDED: 'Concluded' },
  waiting: it ? 'Connessione all’archivio…' : 'Connecting to the archive…',
  mapUnavailable: it
    ? 'La mappa in diretta richiede una sessione attiva.'
    : 'The live map requires an active session.',
  world: it ? 'Mondo' : 'World',
  durableTick: it ? 'Ultimo tick registrato' : 'Last recorded tick',
  engine: it ? 'Motore' : 'Engine',
  engineMismatch: it
    ? 'Serve il motore originale per riprendere questo mondo.'
    : 'This world requires its original engine to resume.',
  speed: it ? 'Velocità' : 'Speed',
  pause: it ? 'Pausa' : 'Pause',
  continue: it ? 'Continua' : 'Continue',
  suspend: it ? 'Sospendi mondo' : 'Suspend world',
  stop: it ? 'Arresta motore' : 'Stop engine',
  census: it ? 'Censimento storico' : 'Historical census',
  coverage: it ? 'Osservazioni registrate dal tick' : 'Observations recorded from tick',
  partial: it
    ? 'L’archivio parte da un salvataggio preesistente.'
    : 'The archive begins at an existing checkpoint.',
  observation: it ? 'Prima osservazione' : 'First observation',
  generation: it ? 'generazione' : 'generation',
  empty: it ? 'Nessuna osservazione in questa pagina.' : 'No observations on this page.',
  previous: it ? 'Indietro' : 'Previous',
  next: it ? 'Avanti' : 'Next',
  unknown: it ? 'Non disponibile' : 'Unavailable',
  connectionError: it
    ? 'Archivio non raggiungibile. Verifica che il processo nativo sia attivo.'
    : 'The archive is unreachable. Verify that the native process is running.',
  censusError: it ? 'Impossibile leggere il censimento.' : 'Could not read the census.',
  controlError: it
    ? 'Il comando non è riuscito. Controlla lo stato del mondo.'
    : 'The command failed. Check the world status.',
}

export default function ArchiveObserver({
  name,
  back,
}: {
  name?: string
  back?: { label: string; run: () => void }
}) {
  const api = window.saeculaObserver!
  const [status, setStatus] = useState<ArchiveStatus>()
  const [runtime, setRuntime] = useState<ArchiveRuntime>()
  const [world, setWorld] = useState<WorldState>()
  const [census, setCensus] = useState<CensusRecord[]>()
  const [cursors, setCursors] = useState([''])
  const [connectionError, setConnectionError] = useState(false)
  const [censusError, setCensusError] = useState(false)
  const [controlError, setControlError] = useState(false)
  const [busy, setBusy] = useState(false)
  const [historyTab, setHistoryTab] = useState<'people' | 'communities'>('people')
  const [atlasPanel, setAtlasPanel] = useState<AtlasPanel | null>(null)
  const selected = useUIStore((state) => state.selectedOrgId)
  const selectOrg = useUIStore((state) => state.selectOrg)
  const currentCursor = cursors[cursors.length - 1]
  const refresh = useRef<() => Promise<void>>(async () => {})

  useEffect(() => {
    let closed = false
    let timer: ReturnType<typeof setTimeout>
    let currentTick: number | undefined
    let worldId: string | undefined
    let pending: Promise<void> | undefined
    let caches: MergeCaches = { organisms: new Map(), animals: new Map(), grid: null, prevWorld: null }
    async function poll() {
      try {
        const [archive, run] = await Promise.all([api.status(), api.runtime()])
        if (closed) return
        if (worldId && worldId !== archive.world_id) {
          currentTick = undefined
          caches = { organisms: new Map(), animals: new Map(), grid: null, prevWorld: null }
          useWorldStore.setState({ world: null, byId: new Map() })
          setWorld(undefined)
          selectOrg(null)
          setCensus(undefined)
          setCursors([''])
          setAtlasPanel(null)
        }
        worldId = archive.world_id
        setStatus(archive)
        setRuntime(run)
        if (run.active && !document.hidden && currentTick !== archive.durable_tick) {
          await loadBinaryFrameDecoder()
          const parsed = parseWorldFrame(await api.snapshot())
          if (parsed.isErr()) throw new Error('Invalid archive frame')
          if (closed) return
          const { next, grid } = mergeFrame(parsed.value, caches)
          caches.grid = grid
          caches.prevWorld = next
          currentTick = next.tick
          useWorldStore.getState().setWorld(next)
          setWorld(next)
        }
        setConnectionError(false)
      } catch {
        if (!closed) setConnectionError(true)
      }
    }
    function pollOnce() {
      return (pending ??= poll().finally(() => {
        pending = undefined
      }))
    }
    async function cycle() {
      await pollOnce()
      if (!closed) timer = setTimeout(() => void cycle(), 1000)
    }
    refresh.current = async () => {
      await pending
      if (!closed) await pollOnce()
    }
    void cycle()
    window.dispatchEvent(new Event('thb-world-ready'))
    return () => {
      closed = true
      clearTimeout(timer)
    }
  }, [api, selectOrg])

  useEffect(() => {
    let closed = false
    if (!status?.world_id) return
    setCensus(undefined)
    setCensusError(false)
    void api
      .individuals(currentCursor)
      .then((rows) => {
        if (!closed) setCensus(rows)
      })
      .catch(() => {
        if (!closed) setCensusError(true)
      })
    return () => {
      closed = true
    }
  }, [api, currentCursor, status?.world_id])

  async function control(run: () => Promise<unknown>) {
    setBusy(true)
    setControlError(false)
    try {
      await run()
    } catch {
      setControlError(true)
    } finally {
      await refresh.current()
      setBusy(false)
    }
  }

  return (
    <div className="saecula-observer">
      <header className="saecula-observer-header">
        <div>
          <h1>Saecula</h1>
          {name && <p>{name}</p>}
        </div>
        <p role="status">{status ? label.states[status.state] : label.waiting}</p>
        <div className="saecula-observer-controls">
          {back && (
            <button disabled={busy} onClick={back.run}>
              {back.label}
            </button>
          )}
          {back && (
            <button
              disabled={busy || !runtime?.active}
              onClick={async () => {
                setBusy(true)
                try {
                  await api.stop()
                  back.run()
                } catch {
                  setControlError(true)
                } finally {
                  setBusy(false)
                }
              }}
            >
              {label.stop}
            </button>
          )}
          <label>
            {label.speed}{' '}
            <select
              disabled={busy || !runtime?.active}
              value={runtime?.speed ?? 1}
              onChange={(event) => void control(() => api.speed(Number(event.target.value)))}
            >
              {[0.25, 0.5, 1, 2, 4, 8].map((speed) => (
                <option key={speed} value={speed}>
                  {speed}×
                </option>
              ))}
            </select>
          </label>
          <button
            disabled={busy || !runtime?.active}
            onClick={() => void control(() => api.pause(!runtime?.paused))}
          >
            {runtime?.paused ? label.continue : label.pause}
          </button>
          <button disabled={busy || !runtime?.active} onClick={() => void control(api.suspend)}>
            {label.suspend}
          </button>
        </div>
      </header>
      {connectionError && (
        <p className="saecula-observer-error" role="alert">
          {label.connectionError}
        </p>
      )}
      {controlError && (
        <p className="saecula-observer-error" role="alert">
          {label.controlError}
        </p>
      )}
      {world && runtime?.active && <AtlasControls world={world} openPanel={setAtlasPanel} />}
      {world && runtime?.active && atlasPanel === 'stats' && (
        <StatsModal world={world} onClose={() => setAtlasPanel(null)} />
      )}
      {world && runtime?.active && atlasPanel === 'civilizations' && (
        <CivStatsModal world={world} onClose={() => setAtlasPanel(null)} allowSceneNavigation={false} />
      )}
      {world && runtime?.active && atlasPanel === 'language' && (
        <LanguageModal
          organisms={world.organisms.filter((person) => person.alive)}
          lineageWords={world.lineage_words}
          sexWords={world.sex_words}
          lineageNames={world.lineage_names}
          onClose={() => setAtlasPanel(null)}
        />
      )}
      {world && runtime?.active && atlasPanel === 'people' && (
        <OrgSearchModal
          organisms={world.organisms}
          lineageNames={world.lineage_names}
          onTrack={(id) => {
            selectOrg(id)
            useUIStore.getState().followOrg(id)
            setHistoryTab('people')
            setAtlasPanel(null)
          }}
          onClose={() => setAtlasPanel(null)}
        />
      )}
      <div className="saecula-observer-layout">
        <main className="saecula-observer-map">
          {world ? (
            <WorldView world={world} />
          ) : (
            <p>{status && !runtime?.active ? label.mapUnavailable : label.waiting}</p>
          )}
        </main>
        <aside className="saecula-observer-archive">
          {status && (
            <>
              <dl>
                <dt>{label.world}</dt>
                <dd title={status.world_id}>{status.world_id.slice(0, 12)}</dd>
                <dt>Seed</dt>
                <dd>{status.seed ?? label.unknown}</dd>
                <dt>{label.durableTick}</dt>
                <dd>{status.durable_tick}</dd>
                <dt>{label.engine}</dt>
                <dd title={status.engine_id}>{status.engine_id.slice(0, 12)}</dd>
              </dl>
              {!status.engine_matches && <p>{label.engineMismatch}</p>}
              <p>
                {label.coverage} {status.start_tick}.
              </p>
              {status.origin === 'existing_checkpoint_partial_history' && <p>{label.partial}</p>}
              <nav className="saecula-history-tabs" aria-label={it ? 'Cronologia' : 'History'}>
                <button aria-pressed={historyTab === 'people'} onClick={() => setHistoryTab('people')}>
                  {label.census}
                </button>
                <button
                  aria-pressed={historyTab === 'communities'}
                  onClick={() => setHistoryTab('communities')}
                >
                  {it ? 'Comunità' : 'Communities'}
                </button>
              </nav>
              {historyTab === 'communities' ? (
                <CommunityView
                  key={status.world_id}
                  onPerson={(id) => {
                    selectOrg(id)
                    setHistoryTab('people')
                  }}
                />
              ) : selected ? (
                <ArchivePersonView key={selected} id={selected} select={selectOrg} />
              ) : (
                <>
                  <h2>{label.census}</h2>
                  {censusError && <p role="alert">{label.censusError}</p>}
                  {census?.length === 0 && <p>{label.empty}</p>}
                  <ul>
                    {census?.map(({ individual, tick }) => (
                      <li key={individual.id}>
                        <button onClick={() => selectOrg(individual.id)}>
                          {individual.custom_name ||
                            `${individual.name} ${individual.surname}`.trim() ||
                            label.unknown}
                        </button>
                        <span>
                          {label.observation} {tick} · {label.generation} {individual.generation}
                        </span>
                      </li>
                    ))}
                  </ul>
                  <nav aria-label={label.census}>
                    <button disabled={cursors.length < 2} onClick={() => setCursors(cursors.slice(0, -1))}>
                      {label.previous}
                    </button>
                    <button
                      disabled={census?.length !== 25}
                      onClick={() => {
                        const last = census?.at(-1)
                        if (last) setCursors([...cursors, last.individual.id])
                      }}
                    >
                      {label.next}
                    </button>
                  </nav>
                </>
              )}
            </>
          )}
        </aside>
      </div>
    </div>
  )
}
