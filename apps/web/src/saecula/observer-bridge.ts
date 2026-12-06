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

declare global {
  interface Window {
    saeculaObserver?: {
      status(): Promise<ArchiveStatus>
      runtime(): Promise<ArchiveRuntime>
      snapshot(): Promise<ArrayBuffer>
      individuals(after: string): Promise<CensusRecord[]>
      pause(paused: boolean): Promise<ArchiveRuntime>
      speed(multiplier: number): Promise<ArchiveRuntime>
      suspend(): Promise<{ tick: number }>
    }
  }
}
