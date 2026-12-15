'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { savePrivatePage } from '@/app/manage/(panel)/settings/actions'
import PasswordInput from '@/components/manage/PasswordInput'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

export default function PrivatePageForm({ enabled, hasPassword }: { enabled: boolean; hasPassword: boolean }) {
  const [state, formAction, pending] = useActionState(savePrivatePage, initialState)
  useResultToast(state)
  const { formRef, onSubmit } = useFormSubmit(formAction, state)

  let placeholder = 'At least 6 characters'
  let hint = 'Visitors enter this once. A cookie keeps them in for 30 days.'
  if (hasPassword) {
    placeholder = 'Leave empty to keep the current password'
    hint = 'A new password logs out everyone who entered the old one.'
  }
  let buttonText = 'Save'
  if (pending) {
    buttonText = 'Saving…'
  }

  return (
    <form ref={formRef} action={formAction} onSubmit={onSubmit} className="manage-form">
      <label className="check-row hint-row">
        <input type="checkbox" name="private_page" value="true" defaultChecked={enabled} />
        <span>
          <strong>Ask visitors for a password</strong>
          <small>
            The status page, its API, badges and share images only open with the password. Signed-in panel users get in without it.
            Updates by email are off while the page is private.
          </small>
        </span>
      </label>
      <label>
        <span>Password</span>
        <PasswordInput name="page_password" autoComplete="new-password" placeholder={placeholder} optional />
        <small className="field-hint">{hint}</small>
      </label>
      <div className="form-actions">
        <button type="submit" className="button-primary" disabled={pending}>
          {buttonText}
        </button>
      </div>
    </form>
  )
}
