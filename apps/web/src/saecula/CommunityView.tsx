import { useEffect, useState } from 'react'
import type { ArchiveEvent, Community, EventCursor } from './observer-bridge'

const it = navigator.language.startsWith('it')
const labels = {
  communities: it ? 'Comunità registrate' : 'Recorded communities',
  back: it ? 'Torna alle comunità' : 'Back to communities',
  history: it ? 'Cronologia' : 'History',
  conflicts: it ? 'Conflitti' : 'Conflicts',
  absent: it
    ? 'Cronologia sociale non disponibile per questo archivio.'
    : 'Social history is unavailable for this archive.',
  empty: it ? 'Nessuna osservazione registrata.' : 'No observations recorded.',
  failure: it ? 'Impossibile leggere la cronologia della comunità.' : 'Could not read the community history.',
  more: it ? 'Carica altri' : 'Load more',
}

function Timeline({
  id,
  conflicts,
  onCommunity,
  onPerson,
}: {
  id: string
  conflicts: boolean
  onCommunity: (id: string) => void
  onPerson: (id: string) => void
}) {
  const api = window.saeculaObserver!
  const [items, setItems] = useState<ArchiveEvent[]>([])
  const [after, setAfter] = useState<EventCursor>()
  const [more, setMore] = useState(false)
  const [available, setAvailable] = useState<boolean>()
  const [error, setError] = useState(false)

  useEffect(() => {
    let active = true
    setMore(false)
    void api
      .communityEvents(id, conflicts, after)
      .then((page) => {
        if (!active) return
        setItems((previous) => (after ? [...previous, ...page.items] : page.items))
        setAvailable(page.available)
        setMore(page.items.length > 0)
      })
      .catch(() => {
        if (active) setError(true)
      })
    return () => {
      active = false
    }
  }, [api, id, conflicts, after])

  return (
    <section>
      {error && <p role="alert">{labels.failure}</p>}
      {available === false && <p>{labels.absent}</p>}
      {available && !items.length && <p>{labels.empty}</p>}
      <ol>
        {items.map(({ sequence, ordinal, observation }) => (
          <li key={`${sequence}:${ordinal}`}>
            <strong>{observation.kind.replace(/([a-z])([A-Z])/g, '$1 $2')}</strong>
            <span>Tick {observation.tick}</span>
                {typeof observation.data?.name === 'string' && <span>{observation.data.name}</span>}
            {observation.communities?.map((party) =>
              party.id === id ? (
                <span key={`${party.role}:${party.id}`} title={party.id}>
                  {party.role} · {party.id.slice(0, 12)}
                </span>
              ) : (
                <button
                  key={`${party.role}:${party.id}`}
                  title={party.id}
                  onClick={() => onCommunity(party.id)}
                >
                  {party.role} · {party.id.slice(0, 12)}
                </button>
              ),
            )}
            {observation.individuals?.map((party) => (
              <button key={`${party.role}:${party.id}`} title={party.id} onClick={() => onPerson(party.id)}>
                {party.role} · {party.id.slice(0, 12)}
              </button>
            ))}
          </li>
        ))}
      </ol>
      {more && (
        <button
          onClick={() => {
            const last = items.at(-1)
            if (last) setAfter([last.sequence, last.ordinal])
          }}
        >
          {labels.more}
        </button>
      )}
    </section>
  )
}

export function CommunityView({ onPerson }: { onPerson: (id: string) => void }) {
  const api = window.saeculaObserver!
  const [communities, setCommunities] = useState<Community[]>([])
  const [after, setAfter] = useState('')
  const [selected, setSelected] = useState<string>()
  const [conflicts, setConflicts] = useState(false)
  const [available, setAvailable] = useState<boolean>()
  const [error, setError] = useState(false)
  const [more, setMore] = useState(false)

  useEffect(() => {
    let active = true
    setMore(false)
    void api
      .communities(after)
      .then((page) => {
        if (!active) return
        setAvailable(page.available)
        setCommunities((previous) => (after ? [...previous, ...page.items] : page.items))
        setMore(page.items.length === 25)
      })
      .catch(() => {
        if (active) setError(true)
      })
    return () => {
      active = false
    }
  }, [api, after])

  if (selected)
    return (
      <div className="saecula-person">
        <button onClick={() => setSelected(undefined)}>{labels.back}</button>
        <h2 title={selected}>{selected.slice(0, 12)}</h2>
        <nav className="saecula-history-tabs" aria-label={labels.history}>
          <button aria-pressed={!conflicts} onClick={() => setConflicts(false)}>
            {labels.history}
          </button>
          <button aria-pressed={conflicts} onClick={() => setConflicts(true)}>
            {labels.conflicts}
          </button>
        </nav>
        <Timeline
          key={`${selected}:${conflicts}`}
          id={selected}
          conflicts={conflicts}
          onCommunity={setSelected}
          onPerson={onPerson}
        />
      </div>
    )

  return (
    <section>
      <h2>{labels.communities}</h2>
      {error && <p role="alert">{labels.failure}</p>}
      {available === false && <p>{labels.absent}</p>}
      {available && !communities.length && <p>{labels.empty}</p>}
      <ul>
        {communities.map((community) => (
          <li key={community.id}>
            <button
              title={community.id}
              onClick={() => {
                setSelected(community.id)
                setConflicts(false)
              }}
            >
              {community.id.slice(0, 12)}
            </button>
          </li>
        ))}
      </ul>
      {more && <button onClick={() => setAfter(communities.at(-1)!.id)}>{labels.more}</button>}
    </section>
  )
}
