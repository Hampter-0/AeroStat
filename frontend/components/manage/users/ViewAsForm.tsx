'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { startViewAs } from '@/app/manage/view-as/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function ViewAsForm({ id, username }: { id: number; username: string }) {
  const [state, formAction, pending] = useActionState(startViewAs, initialState)
  useResultToast(state)
  let buttonText = 'View as ' + username
  if (pending) {
    buttonText = 'Opening…'
  }
  return (
    <form action={formAction} className="manage-form">
      <input type="hidden" name="id" value={id} />
      <p className="panel-intro">
        See the panel exactly as {username} sees it, with their permissions. It ends after an hour or when you press Stop. Security
        settings can&apos;t be changed meanwhile, and the activity log notes it.
      </p>
      <div className="form-actions">
        <button type="submit" className="button-secondary" disabled={pending}>
          {buttonText}
        </button>
      </div>
    </form>
  )
}
