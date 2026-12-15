'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { setMeeting } from '@/app/manage/(panel)/incidents/actions'
import { ExternalLink } from '@/components/icons'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function MeetingPanel({ incidentId, url, canEdit }: { incidentId: number; url: string | null; canEdit: boolean }) {
  const [state, formAction, pending] = useActionState(setMeeting, initialState)
  useResultToast(state)

  if (url) {
    return (
      <div className="meeting-panel">
        <p className="meeting-intro">The team call for this incident. Only people in the panel see it.</p>
        <div className="meeting-current">
          <span className="meeting-url">{url}</span>
          <div className="meeting-buttons">
            <a href={url} target="_blank" rel="noopener noreferrer" className="button-primary">
              <ExternalLink /> Join call
            </a>
            {canEdit && (
              <form action={formAction}>
                <input type="hidden" name="id" value={incidentId} />
                <input type="hidden" name="mode" value="remove" />
                <button type="submit" className="button-secondary" disabled={pending}>
                  Remove
                </button>
              </form>
            )}
          </div>
        </div>
      </div>
    )
  }

  if (!canEdit) {
    return <p className="meeting-intro">No call for this incident yet.</p>
  }

  return (
    <div className="meeting-panel">
      <p className="meeting-intro">Get the team together while you work on it. Paste a link from Zoom, Teams or Meet, or start a Jitsi call with one click. Only people in the panel see it.</p>
      <form action={formAction} className="meeting-form">
        <input type="hidden" name="id" value={incidentId} />
        <input type="url" name="url" placeholder="https://meet.google.com/abc-defg-hij" maxLength={2000} aria-label="Call link" />
        <button type="submit" name="mode" value="link" className="button-secondary" disabled={pending}>
          Save link
        </button>
        <button type="submit" name="mode" value="jitsi" className="button-primary" disabled={pending} formNoValidate>
          Start a Jitsi call
        </button>
      </form>
    </div>
  )
}
