import { lazy } from 'react'

export const ArchiveObserverView = lazy(() => import('./ArchiveObserver'))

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

export interface ArchiveEvent {
  sequence: number
  ordinal: number
  observation: { tick: number; kind: string; reason?: string | null }
}

export interface ArchiveEventPage {
  available: boolean
  items: ArchiveEvent[]
}

declare global {
  interface Window {
    saeculaObserver?: {
      status(): Promise<ArchiveStatus>
      runtime(): Promise<ArchiveRuntime>
      snapshot(): Promise<ArrayBuffer>
      individuals(after: string): Promise<CensusRecord[]>
      person(id: string): Promise<ArchivePerson | null>
      children(id: string, after: string): Promise<string[]>
      events(id: string, domain: EventDomain, after?: EventCursor): Promise<ArchiveEventPage>
      pause(paused: boolean): Promise<ArchiveRuntime>
      speed(multiplier: number): Promise<ArchiveRuntime>
      suspend(): Promise<{ tick: number }>
    }
  }
}
