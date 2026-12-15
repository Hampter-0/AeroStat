'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { acceptInvite } from '@/app/manage/invite-actions'
import PasswordInput from '@/components/manage/PasswordInput'
import { useFormSubmit } from '@/lib/use-form-submit'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function AcceptInviteForm({ token, email }: { token: string; email: string }) {
  const [state, formAction, pending] = useActionState(acceptInvite, initialState)
  useResultToast(state)
  const { formRef, onSubmit } = useFormSubmit(formAction, state)

  let buttonText = 'Create account'
  if (pending) {
    buttonText = 'Creating…'
  }

  return (
    <form ref={formRef} action={formAction} onSubmit={onSubmit} className="manage-form">
      <input type="hidden" name="token" value={token} />
      <label>
        <span>Email</span>
        <input type="email" value={email} readOnly autoComplete="email" />
      </label>
      <label>
        <span>Username</span>
        <input name="username" autoComplete="username" required minLength={2} maxLength={32} pattern="[a-zA-Z0-9._\-]+" autoFocus />
        <small className="field-hint">Letters, digits, dots, dashes and underscores.</small>
      </label>
      <label>
        <span>Password</span>
        <PasswordInput name="password" autoComplete="new-password" placeholder="At least 8 characters" minLength={8} />
      </label>
      <label>
        <span>Repeat password</span>
        <PasswordInput name="repeat" autoComplete="new-password" placeholder="Enter it again" minLength={8} />
      </label>
      <button type="submit" className="button-primary" disabled={pending}>
        {buttonText}
      </button>
    </form>
  )
}
