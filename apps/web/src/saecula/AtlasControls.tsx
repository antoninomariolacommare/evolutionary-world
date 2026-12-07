import { useMemo } from 'react'
import { lineageColor } from '../shared/constants'
import type { WorldState } from '../shared/types'
import { useUIStore } from '../state/store'

export type AtlasPanel = 'stats' | 'civilizations' | 'language' | 'people'

const it = navigator.language.startsWith('it')

const modes = [
  { id: 'physical', name: it ? 'Fisica' : 'Physical', legend: it ? 'Terreno e biomi' : 'Terrain and biomes' },
  {
    id: 'political',
    name: it ? 'Politica' : 'Political',
    legend: it ? 'Rivendicazioni territoriali, non confini legali' : 'Territorial claims, not legal borders',
  },
  {
    id: 'religion',
    name: it ? 'Religioni' : 'Faiths',
    legend: it
      ? 'Posizioni dei fedeli; colori mescolati dove convivono più religioni'
      : 'Adherent locations; colors mix where faiths coexist',
  },
  {
    id: 'food',
    name: it ? 'Cibo' : 'Food',
    legend: it ? 'Verde: cibo; giallo: tracce alimentari' : 'Green: food; yellow: food trails',
  },
  {
    id: 'fertility',
    name: it ? 'Fertilità' : 'Fertility',
    legend: it ? 'Verde intenso: maggiore fertilità' : 'Stronger green: greater fertility',
  },
  {
    id: 'density',
    name: it ? 'Popolazione' : 'Population',
    legend: it ? 'Blu → rosso: densità relativa' : 'Blue → red: relative density',
  },
  {
    id: 'structures',
    name: it ? 'Insediamenti' : 'Settlements',
    legend: it ? 'Arancione: intensità delle strutture' : 'Orange: structure intensity',
  },
  {
    id: 'trails',
    name: it ? 'Percorsi' : 'Trails',
    legend: it ? 'Tracce di cibo, acqua e passaggio' : 'Food, water and travel traces',
  },
  {
    id: 'wealth',
    name: it ? 'Beni personali' : 'Personal goods',
    legend: it ? 'Beni trasportati e strumenti, non reddito' : 'Carried goods and tools, not income',
  },
  {
    id: 'hazard',
    name: it ? 'Pericoli' : 'Hazards',
    legend: it ? 'Rosso intenso: rischio ambientale' : 'Stronger red: environmental hazard',
  },
  {
    id: 'age',
    name: it ? 'Età' : 'Age',
    legend: it ? 'Verde → rosso: età media locale' : 'Green → red: local mean age',
  },
  {
    id: 'threat',
    name: it ? 'Minaccia percepita' : 'Perceived threat',
    legend: it ? 'Paura degli abitanti, non rischio oggettivo' : 'Inhabitants’ fear, not objective hazard',
  },
  {
    id: 'mood',
    name: it ? 'Umore' : 'Mood',
    legend: it ? 'Giallo: positivo; rosso: negativo' : 'Yellow: positive; red: negative',
  },
]

export function AtlasControls({
  world,
  openPanel,
}: {
  world: WorldState
  openPanel: (panel: AtlasPanel) => void
}) {
  const overlay = useUIStore((state) => state.overlay)
  const territory = useUIStore((state) => state.viewFlags.territory)
  const tradeRoutes = useUIStore((state) => state.viewFlags.tradeRoutes)
  const setOverlay = useUIStore((state) => state.setOverlay)
  const setTerritoryView = useUIStore((state) => state.setTerritoryView)
  const setViewFlag = useUIStore((state) => state.setViewFlag)
  const mode = territory ? 'political' : (overlay ?? 'physical')
  const description = modes.find((item) => item.id === mode)?.legend

  const faiths = useMemo(() => {
    const counts = new Map<string, number>()
    for (const person of world.organisms) {
      if (!person.alive || !person.religion_id) continue
      counts.set(person.religion_id, (counts.get(person.religion_id) ?? 0) + 1)
    }
    const names = new Map<string, string>(world.religions?.map((religion) => [religion.id, religion.name]))
    return [...counts]
      .sort((a, b) => b[1] - a[1])
      .map(([id, count]) => ({
        id,
        name: names.get(id) ?? id,
        count,
      }))
  }, [world.organisms, world.religions])

  const claims = useMemo(
    () => [...new Set(world.territory?.claimed.map((claim) => claim.lid) ?? [])],
    [world.territory],
  )

  function changeMode(id: string) {
    setTerritoryView(id === 'political')
    setOverlay(id === 'political' || id === 'physical' ? null : id)
    setViewFlag('fertility', false)
    setViewFlag('hazard', false)
    setViewFlag('trails', false)
  }

  return (
    <section className="saecula-atlas" aria-label={it ? 'Atlante del mondo' : 'World atlas'}>
      <div className="saecula-atlas-actions">
        <label>
          {it ? 'Mappa' : 'Map'}{' '}
          <select value={mode} onChange={(event) => changeMode(event.target.value)}>
            {modes.map((item) => (
              <option key={item.id} value={item.id}>
                {item.name}
              </option>
            ))}
          </select>
        </label>
        <label>
          <input
            type="checkbox"
            checked={tradeRoutes}
            onChange={(event) => setViewFlag('tradeRoutes', event.target.checked)}
          />{' '}
          {it ? 'Rotte commerciali' : 'Trade routes'}
        </label>
        <button onClick={() => openPanel('stats')}>{it ? 'Osservatorio' : 'World statistics'}</button>
        <button onClick={() => openPanel('civilizations')}>{it ? 'Civiltà' : 'Civilizations'}</button>
        <button onClick={() => openPanel('language')}>{it ? 'Lessico' : 'Vocabulary'}</button>
        <button onClick={() => openPanel('people')}>{it ? 'Cerca individui' : 'Find people'}</button>
      </div>
      <div className="saecula-atlas-legend">
        <span>{description}</span>
        <span>
          {it ? 'Fotogramma' : 'Snapshot'}: {world.tick.toLocaleString()}
        </span>
        {mode === 'political' &&
          claims.map((id) => (
            <span key={id}>
              <i style={{ backgroundColor: lineageColor(id) }} />
              {world.lineage_names?.[id] ?? id}
            </span>
          ))}
        {mode === 'political' && claims.length === 0 && (
          <span>{it ? 'Nessuna rivendicazione registrata' : 'No recorded claims'}</span>
        )}
        {mode === 'religion' &&
          faiths.map(({ id, name, count }) => (
            <span key={id}>
              <i style={{ backgroundColor: lineageColor(`faith:${id}`) }} />
              {name}: {count.toLocaleString()}
            </span>
          ))}
        {mode === 'religion' && faiths.length === 0 && (
          <span>{it ? 'Nessuna adesione religiosa osservata' : 'No observed religious affiliation'}</span>
        )}
      </div>
    </section>
  )
}
