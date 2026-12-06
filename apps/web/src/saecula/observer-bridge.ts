import { lazy } from 'react'

export const ArchiveObserverView = lazy(() => import('./ArchiveDesktop'))

export interface ArchiveStatus {
  state: 'ACTIVE' | 'SUSPENDED' | 'CONCLUDED'
  world_id: string
  engine_id: string
  engine_matches: boolean
  seed: string | null
  start_tick: number
  durable_tick: number
  origin: string
}

export interface ArchiveRuntime {
  active: boolean
  paused: boolean
  speed: number
}

export interface CensusRecord {
  tick: number
  individual: {
    id: string
    name: string
    surname: string
    custom_name: string | null
    generation: number
  }
}

export type EventDomain = 'vital' | 'social'
export type EventCursor = [sequence: number, ordinal: number]

export interface ArchivePerson {
  first: CensusRecord
  parents: [role: string, id: string][]
}

export interface LivePerson {
  tick: number
  health: number
  energy: number
  hydration: number
  personality?: string[]
  memories: { text: string; tick: number }[]
  friends?: Record<string, string>
  partner_id?: string
}

export interface ArchiveEvent {
  sequence: number
  ordinal: number
  observation: {
    tick: number
    kind: string
    reason?: string | null
    communities?: { role: string; id: string }[]
    individuals?: { role: string; id: string }[]
    data?: { name?: string | null }
  }
}

export interface ArchiveEventPage {
  available: boolean
  items: ArchiveEvent[]
}

export interface CatalogWorld {
  id: string
  name: string
  seed: string
  status?: ArchiveStatus
  reachable: boolean
  problem?: string
}

export interface Community {
  id: string
  first_sequence: number
  first_ordinal: number
}

declare global {
  interface Window {
    saeculaObserver?: {
      catalogMode(): Promise<boolean>
      listWorlds(): Promise<CatalogWorld[]>
      importWorld(): Promise<void>
      createWorld(name: string, seed: string): Promise<string>
      openWorld(id: string, resume: boolean): Promise<void>
      concludeWorld(id: string): Promise<void>
      closeWorld(): Promise<void>
      status(): Promise<ArchiveStatus>
      runtime(): Promise<ArchiveRuntime>
      snapshot(): Promise<ArrayBuffer>
      individuals(after: string): Promise<CensusRecord[]>
      communities(after: string): Promise<{ available: boolean; items: Community[] }>
      communityEvents(id: string, conflicts: boolean, after?: EventCursor): Promise<ArchiveEventPage>
      person(id: string): Promise<ArchivePerson | null>
      livePerson(id: string): Promise<LivePerson | null>
      children(id: string, after: string): Promise<string[]>
      events(id: string, domain: EventDomain, after?: EventCursor): Promise<ArchiveEventPage>
      pause(paused: boolean): Promise<ArchiveRuntime>
      speed(multiplier: number): Promise<ArchiveRuntime>
      suspend(): Promise<{ tick: number }>
      stop(): Promise<void>
    }
  }
}
