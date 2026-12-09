'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { pauseService } from '@/app/manage/(panel)/services/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function PauseCard({ serviceId, pausedText }: { serviceId: string; pausedText: string | null }) {
  const [state, formAction, pending] = useActionState(pauseService, initialState)
  useResultToast(state)

  let title = 'Pause checks'
  let description = 'No checks and no alerts while it is paused. The status page shows it as paused, and the paused time doesn’t count in its uptime.'
  let buttonText = 'Pause'
  let nextValue = 'true'
  if (pausedText) {
    title = 'Paused'
    description = 'Paused since ' + pausedText + '. Resume it to start checking again.'
    buttonText = 'Resume'
    nextValue = 'false'
  }
  if (pending) {
    buttonText = 'Saving…'
  }

  return (
    <section className="manage-panel">
      <div className="pause-card">
        <div>
          <h2>{title}</h2>
          <p>{description}</p>
        </div>
        <form action={formAction}>
          <input type="hidden" name="id" value={serviceId} />
          <input type="hidden" name="paused" value={nextValue} />
          <button type="submit" className="button-secondary" disabled={pending}>
            {buttonText}
          </button>
        </form>
      </div>
    </section>
  )
}
