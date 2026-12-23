'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { clearHistory } from '@/app/manage/(panel)/services/actions'
import { useConfirmedSubmit } from '@/components/manage/confirm/Confirm'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function ClearHistoryForm({ serviceId, serviceName }: { serviceId: string; serviceName: string }) {
  const [state, action, pending] = useActionState(clearHistory, initialState)
  useResultToast(state)
  const confirm = useConfirmedSubmit(action, {
    title: 'Clear the check history of ' + serviceName + '?',
    message: 'Its checks, uptime days, slow periods and server figures are removed, so the status page starts fresh for this service. Incidents and maintenance stay. This cannot be undone.',
    confirmText: 'Clear history',
    danger: true,
  })

  return (
    <form action={action} onSubmit={confirm} className="danger-zone">
      <input type="hidden" name="id" value={serviceId} />
      <p>Removes every check, uptime day, slow period and server figure of this service. The service itself and its settings stay.</p>
      <button type="submit" className="button-danger" disabled={pending}>
        Clear history
      </button>
    </form>
  )
}
