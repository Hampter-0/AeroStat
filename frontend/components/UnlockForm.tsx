'use client'

import { useActionState, useEffect, useRef } from 'react'
import type { FormState } from '@/app/manage/actions'
import { unlock } from '@/app/unlock/actions'
import LoginHeading from '@/components/manage/LoginHeading'
import PasswordInput from '@/components/manage/PasswordInput'
import { useResultToast } from '@/components/manage/toast/Toasts'

const initialState: FormState = { error: null, success: null }

export default function UnlockForm({ next, siteName }: { next: string; siteName: string }) {
  const [state, formAction, pending] = useActionState(unlock, initialState)
  useResultToast(state)
  const passwordRef = useRef<HTMLInputElement>(null)

  useEffect(
    function () {
      if (state.error && passwordRef.current) {
        passwordRef.current.value = ''
        passwordRef.current.focus()
      }
    },
    [state],
  )

  let buttonText = 'Open status page'
  if (pending) {
    buttonText = 'Opening…'
  }

  return (
    <>
      <LoginHeading
        title="Private status page"
        subtitle={
          <>
            Enter the password to see the status of <strong>{siteName}</strong>
          </>
        }
      />
      <div className="manage-login-card">
        <form action={formAction} className="manage-form">
          <input type="hidden" name="next" value={next} />
          <label>
            <span>Password</span>
            <PasswordInput name="password" autoComplete="current-password" placeholder="Enter the password" inputRef={passwordRef} autoFocus />
          </label>
          <button type="submit" className="button-primary" disabled={pending}>
            {buttonText}
          </button>
        </form>
      </div>
    </>
  )
}
