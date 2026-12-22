export type UpdatePhase = 'idle' | 'requested' | 'downloading' | 'restarting' | 'done' | 'failed'

export interface UpdaterState {
  available: boolean
  phase: UpdatePhase
  finished_seconds: number | null
  log: string | null
}

export function updateRunning(phase: UpdatePhase): boolean {
  return phase === 'requested' || phase === 'downloading' || phase === 'restarting'
}
