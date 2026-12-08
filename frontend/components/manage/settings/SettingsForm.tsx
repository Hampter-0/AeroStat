'use client'

import { useActionState, useEffect, useRef, type FormEvent, type ReactNode } from 'react'
import type { FormState } from '@/app/manage/actions'
import { saveSettings } from '@/app/manage/(panel)/settings/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { useFormSubmit, useKeepValuesSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

type Props = {
  children: ReactNode
  hideSave?: boolean
  onSaved?: (sent: FormData) => void
}

export default function SettingsForm({ children, hideSave, onSaved }: Props) {
  const [state, formAction, pending] = useActionState(saveSettings, initialState)
  useResultToast(state)
  const { formRef, onSubmit } = useFormSubmit(formAction, state)
  const keepValuesSubmit = useKeepValuesSubmit(formAction)
  const sent = useRef<FormData | null>(null)
  const savedRef = useRef(onSaved)

  useEffect(function () {
    savedRef.current = onSaved
  })

  useEffect(
    function () {
      if (state.success && sent.current && savedRef.current) {
        savedRef.current(sent.current)
      }
    },
    [state],
  )

  function submit(event: FormEvent<HTMLFormElement>) {
    if (!onSaved) {
      onSubmit(event)
      return
    }
    const submitter = (event.nativeEvent as SubmitEvent).submitter
    sent.current = new FormData(event.currentTarget, submitter)
    keepValuesSubmit(event)
  }

  let buttonText = 'Save'
  if (pending) {
    buttonText = 'Saving…'
  }

  let guard: string | undefined = undefined
  let resetRef: typeof formRef | undefined = formRef
  if (onSaved) {
    guard = 'own'
    resetRef = undefined
  }

  return (
    <form ref={resetRef} action={formAction} onSubmit={submit} className="manage-form" data-unsaved-ignore={guard}>
      {children}
      {!hideSave && (
        <div className="form-actions">
          <button type="submit" className="button-primary" disabled={pending}>
            {buttonText}
          </button>
        </div>
      )}
    </form>
  )
}
