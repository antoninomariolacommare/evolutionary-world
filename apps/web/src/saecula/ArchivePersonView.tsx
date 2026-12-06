import { useEffect, useState } from 'react'
import type { ArchiveEvent, ArchivePerson, EventCursor, EventDomain, LivePerson } from './observer-bridge'

const it = navigator.language.startsWith('it')
const copy = {
  current: it ? 'Osservazione in diretta' : 'Live observation',
  health: it ? 'Salute' : 'Health',
  energy: it ? 'Energia' : 'Energy',
  hydration: it ? 'Idratazione' : 'Hydration',
  memories: it ? 'Ricordi attuali' : 'Current memories',
  relationships: it ? 'Relazioni attuali' : 'Current relationships',
  close: it ? 'Torna al censimento' : 'Back to census',
  loading: it ? 'Lettura della scheda…' : 'Loading the record…',
  missing: it ? 'Nessuna registrazione per questa persona.' : 'No archived record for this person.',
  error: it ? 'Impossibile leggere questa parte dell’archivio.' : 'Could not read this part of the archive.',
  first: it ? 'Prima osservazione al tick' : 'First observed at tick',
  generation: it ? 'Generazione' : 'Generation',
  genealogy: it ? 'Genealogia registrata' : 'Recorded genealogy',
  mother: it ? 'Madre' : 'Mother',
  father: it ? 'Padre' : 'Father',
  children: it ? 'Figli registrati' : 'Recorded children',
  noParents: it ? 'Genitori non registrati.' : 'No recorded parents.',
  noChildren: it ? 'Nessun figlio registrato.' : 'No recorded children.',
  vital: it ? 'Eventi di vita' : 'Life events',
  social: it ? 'Eventi sociali' : 'Social events',
  unavailable: it
    ? 'Questo archivio non contiene la cronologia sociale.'
    : 'This archive does not support social history.',
  noEvents: it ? 'Nessun evento registrato.' : 'No recorded events.',
  more: it ? 'Carica altri' : 'Load more',
}

const eventNames: Record<string, string> = it
  ? {
      IndividualObserved: 'Prima osservazione',
      IndividualBorn: 'Nascita',
      PregnancyEnded: 'Fine della gravidanza',
      IndividualDied: 'Morte',
      IndividualRevived: 'Ritorno in vita',
      MembershipObserved: 'Appartenenza osservata',
      MembershipChanged: 'Cambio di appartenenza',
    }
  : {
      IndividualObserved: 'First observation',
      IndividualBorn: 'Birth',
      PregnancyEnded: 'Pregnancy ended',
      IndividualDied: 'Death',
      IndividualRevived: 'Revival',
      MembershipObserved: 'Membership observed',
      MembershipChanged: 'Membership changed',
    }

function PersonEvents({
  id,
  domain,
  select,
}: {
  id: string
  domain: EventDomain
  select: (id: string) => void
}) {
  const api = window.saeculaObserver!
  const [events, setEvents] = useState<ArchiveEvent[]>([])
  const [available, setAvailable] = useState<boolean>()
  const [after, setAfter] = useState<EventCursor>()
  const [more, setMore] = useState(false)
  const [failure, setFailure] = useState(false)
  const [loading, setLoading] = useState(true)

  useEffect(() => {
    let closed = false
    setLoading(true)
    setFailure(false)
    void api
      .events(id, domain, after)
      .then(({ available, items }) => {
        if (closed) return
        setAvailable(available)
        setEvents((current) => (after ? [...current, ...items] : items))
        setMore(items.length > 0)
      })
      .catch(() => {
        if (!closed) setFailure(true)
      })
      .finally(() => {
        if (!closed) setLoading(false)
      })
    return () => {
      closed = true
    }
  }, [api, id, domain, after])

  return (
    <section>
      <h3>{copy[domain]}</h3>
      {failure ? <p role="alert">{copy.error}</p> : available === false ? <p>{copy.unavailable}</p> : null}
      {available && events.length === 0 && !loading && <p>{copy.noEvents}</p>}
      <ul>
        {events.map(({ sequence, ordinal, observation }) => (
          <li key={`${sequence}:${ordinal}`}>
            <strong>
              {eventNames[observation.kind] ??
                observation.kind.replace(/([a-z])([A-Z])/g, '$1 $2').replaceAll('_', ' ')}
            </strong>
            <span>
              Tick {observation.tick}
              {observation.reason && ` · ${observation.reason}`}
            </span>
            {observation.individuals
              ?.filter((party) => party.id !== id)
              .map((party) => (
                <button key={`${party.role}:${party.id}`} title={party.id} onClick={() => select(party.id)}>
                  {party.role} · {party.id.slice(0, 12)}
                </button>
              ))}
          </li>
        ))}
      </ul>
      {more && (
        <button
          disabled={loading}
          onClick={() => {
            const last = events.at(-1)
            if (last) setAfter([last.sequence, last.ordinal])
          }}
        >
          {copy.more}
        </button>
      )}
    </section>
  )
}

export function ArchivePersonView({ id, select }: { id: string; select: (id: string | null) => void }) {
  const api = window.saeculaObserver!
  const [person, setPerson] = useState<ArchivePerson | null>()
  const [live, setLive] = useState<LivePerson | null>()
  const [children, setChildren] = useState<string[]>([])
  const [failure, setFailure] = useState(false)
  const [childFailure, setChildFailure] = useState(false)
  const [childCursor, setChildCursor] = useState('')
  const [moreChildren, setMoreChildren] = useState(false)
  const [loadingChildren, setLoadingChildren] = useState(true)

  useEffect(() => {
    let closed = false
    let timer: ReturnType<typeof setTimeout>
    async function refreshLive() {
      try {
        const state = await api.livePerson(id)
        if (!closed) setLive(state)
      } catch {
        if (!closed) setLive(null)
      }
      if (!closed) timer = setTimeout(() => void refreshLive(), 2000)
    }
    void refreshLive()
    return () => {
      closed = true
      clearTimeout(timer)
    }
  }, [api, id])

  useEffect(() => {
    let closed = false
    void api
      .person(id)
      .then((value) => {
        if (!closed) setPerson(value)
      })
      .catch(() => {
        if (!closed) setFailure(true)
      })
    return () => {
      closed = true
    }
  }, [api, id])

  useEffect(() => {
    let closed = false
    setLoadingChildren(true)
    setChildFailure(false)
    void api
      .children(id, childCursor)
      .then((page) => {
        if (closed) return
        setChildren((current) => (childCursor ? [...current, ...page] : page))
        setMoreChildren(page.length === 25)
      })
      .catch(() => {
        if (!closed) setChildFailure(true)
      })
      .finally(() => {
        if (!closed) setLoadingChildren(false)
      })
    return () => {
      closed = true
    }
  }, [api, id, childCursor])

  const individual = person?.first.individual
  return (
    <div className="saecula-person">
      <button onClick={() => select(null)}>{copy.close}</button>
      {!person && <p role="status">{failure ? copy.error : person === null ? copy.missing : copy.loading}</p>}
      {person && individual && (
        <>
          <h2>
            {individual.custom_name || `${individual.name} ${individual.surname}`.trim() || individual.id}
          </h2>
          <p>
            {copy.first} {person.first.tick} · {copy.generation} {individual.generation}
          </p>
          {live && (
            <section className="saecula-live-person">
              <h3>
                {copy.current} · Tick {live.tick}
              </h3>
              <p>
                {copy.health} {live.health.toFixed(2)} · {copy.energy} {live.energy.toFixed(2)} ·{' '}
                {copy.hydration} {live.hydration.toFixed(2)}
              </p>
              {!!live.personality?.length && <p>{live.personality.join(', ')}</p>}
              {(live.partner_id || Object.keys(live.friends ?? {}).length > 0) && (
                <>
                  <h4>{copy.relationships}</h4>
                  <ul>
                    {[...new Set([live.partner_id, ...Object.keys(live.friends ?? {})].filter(Boolean))].map(
                      (related) => (
                        <li key={related}>
                          <button onClick={() => select(related!)}>
                            {live.friends?.[related!] || related}
                          </button>
                        </li>
                      ),
                    )}
                  </ul>
                </>
              )}
              {!!live.memories.length && (
                <>
                  <h4>{copy.memories}</h4>
                  <ul>
                    {live.memories.map((memory, index) => (
                      <li key={`${memory.tick}:${index}`}>
                        <span>{memory.text}</span>
                      </li>
                    ))}
                  </ul>
                </>
              )}
            </section>
          )}
          <section>
            <h3>{copy.genealogy}</h3>
            {person.parents.length === 0 && <p>{copy.noParents}</p>}
            <ul>
              {person.parents.map(([role, parent]) => (
                <li key={`${role}:${parent}`}>
                  <button title={parent} onClick={() => select(parent)}>
                    {role === 'mother' ? copy.mother : role === 'father' ? copy.father : role} ·{' '}
                    {parent.slice(0, 12)}
                  </button>
                </li>
              ))}
            </ul>
            <h4>{copy.children}</h4>
            {childFailure ? (
              <p role="alert">{copy.error}</p>
            ) : (
              !loadingChildren && !children.length && <p>{copy.noChildren}</p>
            )}
            <ul>
              {children.map((child) => (
                <li key={child}>
                  <button title={child} onClick={() => select(child)}>
                    {child.slice(0, 12)}
                  </button>
                </li>
              ))}
            </ul>
            {moreChildren && (
              <button disabled={loadingChildren} onClick={() => setChildCursor(children.at(-1)!)}>
                {copy.more}
              </button>
            )}
          </section>
          <PersonEvents id={id} domain="vital" select={select} />
          <PersonEvents id={id} domain="social" select={select} />
        </>
      )}
    </div>
  )
}
