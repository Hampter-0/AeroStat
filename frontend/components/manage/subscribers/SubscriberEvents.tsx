'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { saveSubscriberEvents } from '@/app/manage/(panel)/subscribers/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { EVENT_GROUPS } from '@/lib/notifications'
import { SUBSCRIBER_EVENTS } from '@/lib/subscribers'

const initialState: FormState = { error: null, success: null }

export default function SubscriberEvents({ events, canEdit }: { events: string[]; canEdit: boolean }) {
  const [state, formAction, pending] = useActionState(saveSubscriberEvents, initialState)
  useResultToast(state)

  let saveText = 'Save'
  if (pending) {
    saveText = 'Saving...'
  }

  return (
    <form action={formAction} className="manage-form subscriber-events">
      <div>
        <h2>What they get</h2>
        <p>
          Incidents and maintenance are what you post yourself. Down and back up come from the checks, so subscribers hear
          about an outage before anyone posts. They never get the error or the check log, and no reminders while it stays
          down.
        </p>
      </div>
      {EVENT_GROUPS.map(function (group) {
        const shown = group.events.filter(function (event) {
          return SUBSCRIBER_EVENTS.includes(event.id)
        })
        if (shown.length === 0) {
          return null
        }
        return (
          <fieldset className="notification-group" key={group.title} disabled={!canEdit}>
            <legend>{group.title}</legend>
            <div className="permission-grid">
              {shown.map(function (event) {
                return (
                  <label className="check-row hint-row" key={event.id}>
                    <input type="checkbox" name="events" value={event.id} defaultChecked={events.includes(event.id)} />
                    <span>
                      <strong>{event.label}</strong>
                      <small>{event.hint}</small>
                    </span>
                  </label>
                )
              })}
            </div>
          </fieldset>
        )
      })}
      {canEdit && (
        <div className="form-actions">
          <button type="submit" className="button-primary" disabled={pending}>
            {saveText}
          </button>
        </div>
      )}
    </form>
  )
}
