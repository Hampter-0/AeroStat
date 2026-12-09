'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { deleteSubscriber } from '@/app/manage/(panel)/subscribers/actions'
import { useConfirmedSubmit } from '@/components/manage/confirm/Confirm'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function RemoveSubscriber({ id, email }: { id: number; email: string }) {
  const [state, formAction, pending] = useActionState(deleteSubscriber, initialState)
  useResultToast(state)
  const confirmRemove = useConfirmedSubmit(formAction, {
    title: 'Remove ' + email + '?',
    message: 'They get no more updates. They can subscribe again on the status page.',
    confirmText: 'Remove',
    danger: true,
  })

  return (
    <form action={formAction} onSubmit={confirmRemove}>
      <input type="hidden" name="id" value={id} />
      <button type="submit" className="link-button danger" disabled={pending}>
        Remove
      </button>
    </form>
  )
}
