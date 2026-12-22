'use client'

import { useActionState, useState } from 'react'
import DateTimeField from '@/components/manage/DateTimeField'
import type { FormState } from '@/app/manage/actions'
import type { ConfirmOptions } from '@/components/manage/confirm/Confirm'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { formatStatus } from '@/lib/format'
import { zoneAbbreviation } from '@/lib/time'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

export default function PostUpdateForm({
  parentId,
  currentStatus,
  statuses,
  hints,
  action,
  timezone = null,
  stillDown = [],
}: {
  parentId: number
  currentStatus: string
  statuses: string[]
  hints: Record<string, string>
  action: (state: FormState, formData: FormData) => Promise<FormState>
  timezone?: string | null
  /** Affected services that are down now. Resolving asks to confirm first. */
  stillDown?: string[]
}) {
  const [state, formAction, pending] = useActionState(action, initialState)
  useResultToast(state)
  const [status, setStatus] = useState(currentStatus)

  let warning: ConfirmOptions | undefined
  if (status === 'resolved' && stillDown.length > 0) {
    let names = stillDown.join(', ') + ' is still down.'
    if (stillDown.length > 1) {
      names = stillDown.join(', ') + ' are still down.'
    }
    warning = {
      title: 'Resolve while it is still down?',
      message: names + ' Visitors keep seeing the outage, but no incident explains it anymore.',
      confirmText: 'Resolve anyway',
      danger: true,
    }
  }
  const { formRef, onSubmit } = useFormSubmit(formAction, state, warning)

  let buttonText = 'Post update'
  if (pending) {
    buttonText = 'Posting…'
  }

  function changeStatus(event: React.ChangeEvent<HTMLSelectElement>) {
    setStatus(event.target.value)
  }

  return (
    <form ref={formRef} action={formAction} onSubmit={onSubmit} className="manage-form" key={currentStatus}>
      <input type="hidden" name="id" value={parentId} />
      <label>
        <span>Status</span>
        <select name="status" value={status} onChange={changeStatus} required>
          {statuses.map(function (value) {
            return (
              <option value={value} key={value}>
                {formatStatus(value)}
              </option>
            )
          })}
        </select>
        {hints[status] && <small className="field-hint">{hints[status]}</small>}
      </label>
      <label>
        <span>Message</span>
        <textarea name="message" rows={3} required placeholder="What changed? This is shown on the status page." />
      </label>
      {timezone && (
        <label className="update-time">
          <span>Time ({zoneAbbreviation(timezone)})</span>
          <DateTimeField name="created_at" placeholder="Now" timezone={timezone} />
          <small className="field-hint">Leave empty for now. An earlier time adds it to the timeline without a notification.</small>
        </label>
      )}
      <div className="form-actions">
        <button type="submit" className="button-primary" disabled={pending}>
          {buttonText}
        </button>
      </div>
    </form>
  )
}
