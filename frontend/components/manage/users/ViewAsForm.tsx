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
    <form action={formAction} className="view-as-form">
      <input type="hidden" name="id" value={id} />
      <p>
        See the panel exactly as {username} sees it, with their permissions. You can only look, nothing can be
        changed. It ends after an hour or when you choose Stop viewing, and the activity log notes it.
      </p>
      <button type="submit" className="button-secondary" disabled={pending}>
        {buttonText}
      </button>
    </form>
  )
}
