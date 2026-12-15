'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { dismissNotice } from '@/app/manage/(panel)/dismiss-actions'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function DismissNotice({ noticeKey }: { noticeKey: string }) {
  const [state, formAction, pending] = useActionState(dismissNotice, initialState)
  useResultToast(state)

  let text = 'Dismiss'
  if (pending) {
    text = 'Dismissing…'
  }

  return (
    <form action={formAction}>
      <input type="hidden" name="key" value={noticeKey} />
      <button type="submit" className="button-secondary" disabled={pending}>
        {text}
      </button>
    </form>
  )
}
