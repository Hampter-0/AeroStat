'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { dismissBackupFailure } from '@/app/manage/(panel)/system/backup-actions'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function DismissBackupWarning() {
  const [state, formAction, pending] = useActionState(dismissBackupFailure, initialState)
  useResultToast(state)

  let text = 'Dismiss'
  if (pending) {
    text = 'Dismissing…'
  }

  return (
    <form action={formAction}>
      <button type="submit" className="button-secondary" disabled={pending}>
        {text}
      </button>
    </form>
  )
}
