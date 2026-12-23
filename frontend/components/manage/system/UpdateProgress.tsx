'use client'

import { useEffect, useState } from 'react'
import { Check } from '@/components/icons'
import { updateRunning, type UpdatePhase } from '@/lib/updater'

const POLL_MS = 2000
const REQUEST_TIMEOUT_MS = 8000
const SLOW_AFTER_MS = 5 * 60 * 1000

const STEPS = ['Start the update', 'Download the new version', 'Restart AeroStatus']

/**
 * Follows a running update and reloads the page when it ended. The panel itself restarts halfway,
 * so a request that fails means the restart is going on.
 */
export default function UpdateProgress({ from, to, startPhase }: { from: string; to: string | null; startPhase: UpdatePhase }) {
  const [phase, setPhase] = useState(startPhase)
  const [slow, setSlow] = useState(false)

  useEffect(function () {
    let stopped = false
    let timer = 0
    const startedAt = Date.now()

    async function poll() {
      let next: UpdatePhase = 'restarting'
      let ended = false
      try {
        const res = await fetch('/manage/update-state', { cache: 'no-store', signal: AbortSignal.timeout(REQUEST_TIMEOUT_MS) })
        if (res.ok) {
          const body: { phase: UpdatePhase } = await res.json()
          next = body.phase
          ended = !updateRunning(next)
        } else if (res.status === 401 || res.status === 403) {
          ended = true
        }
      } catch {
        next = 'restarting'
      }
      if (stopped) {
        return
      }
      if (ended) {
        window.location.reload()
        return
      }
      setPhase(next)
      setSlow(Date.now() - startedAt > SLOW_AFTER_MS)
      timer = window.setTimeout(poll, POLL_MS)
    }

    timer = window.setTimeout(poll, POLL_MS)
    return function () {
      stopped = true
      window.clearTimeout(timer)
    }
  }, [])

  let current = 0
  if (phase === 'downloading') {
    current = 1
  } else if (phase === 'restarting') {
    current = 2
  }
  let title = 'Updating AeroStatus'
  if (to) {
    title = 'Updating from v' + from + ' to v' + to
  }

  return (
    <div className="update-progress">
      <strong>{title}</strong>
      <ol>
        {STEPS.map(function (step, index) {
          let className = ''
          let ariaCurrent: 'step' | undefined
          if (index < current) {
            className = 'done'
          } else if (index === current) {
            className = 'active'
            ariaCurrent = 'step'
          }
          return (
            <li key={step} className={className} aria-current={ariaCurrent}>
              <span className="update-step-mark" aria-hidden="true">
                {className === 'done' && <Check size={12} />}
              </span>
              {step}
            </li>
          )
        })}
      </ol>
      <p role="status">
        {!slow && 'You keep seeing the old version until AeroStatus restarts. This page reloads by itself when the update is done.'}
        {slow && 'This takes longer than usual. Run docker compose logs backend on the server to see what it is doing.'}
      </p>
    </div>
  )
}
