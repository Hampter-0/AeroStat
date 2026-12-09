'use client'

import { useActionState, useState, useTransition, type Ref } from 'react'
import type { FormState } from '@/app/manage/actions'
import { removePushChannel, savePushChannel, testPushChannel } from '@/app/manage/(panel)/settings/actions'
import { X } from '@/components/icons'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import { useResultToast, useToast } from '@/components/manage/toast/Toasts'
import type { PushChannel, PushView } from '@/lib/push-channels'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

export default function PushChannelDialog({ dialogRef, channel, view, onClose }: { dialogRef: Ref<HTMLDialogElement>; channel: PushChannel; view: PushView | undefined; onClose: () => void }) {
  const show = useToast()
  const confirm = useConfirm()
  const [state, formAction, pending] = useActionState(savePushChannel.bind(null, channel.kind), initialState)
  useResultToast(state)
  const { formRef, onSubmit } = useFormSubmit(formAction, state)
  const [seenState, setSeenState] = useState(state)
  const [busy, startBusy] = useTransition()

  if (state !== seenState) {
    setSeenState(state)
    if (state.success) {
      onClose()
    }
  }

  let configured = false
  let values: Record<string, string> = {}
  let secretsSet: string[] = []
  if (view) {
    configured = view.configured
    values = view.values
    secretsSet = view.secrets_set
  }

  function sendTest() {
    startBusy(async function () {
      const result = await testPushChannel(channel.kind)
      if (result.error) {
        show(result.error, 'error')
      } else {
        show(result.success || 'Sent', 'success')
      }
    })
  }

  function remove() {
    confirm({ title: 'Remove ' + channel.name + '?', message: 'The saved settings and tokens are deleted. Nothing is sent to ' + channel.name + ' any more.', confirmText: 'Remove', danger: true }).then(function (ok) {
      if (!ok) {
        return
      }
      startBusy(async function () {
        const result = await removePushChannel(channel.kind)
        if (result.error) {
          show(result.error, 'error')
          return
        }
        show(result.success || 'Removed', 'success')
        onClose()
      })
    })
  }

  let saveText = 'Save'
  if (pending) {
    saveText = 'Saving…'
  }
  let testText = 'Send test'
  if (busy) {
    testText = 'Working…'
  }

  return (
    <dialog ref={dialogRef} className="activity-dialog integration-dialog" aria-label={channel.name}>
      <div className="activity-dialog-head">
        <div>
          <h2>{channel.name}</h2>
          <p>{channel.intro}</p>
        </div>
        <button type="button" className="icon-button" onClick={onClose} aria-label="Close">
          <X />
        </button>
      </div>
      <form ref={formRef} action={formAction} onSubmit={onSubmit} className="manage-form integration-dialog-body">
        {channel.fields.map(function (field) {
          if (field.secret) {
            const saved = secretsSet.includes(field.id)
            let placeholder = field.placeholder
            let hint = field.hint
            if (saved) {
              placeholder = 'Saved, leave empty to keep it'
              hint = 'Saved. Type a new one to replace it.'
            }
            return (
              <label key={field.id}>
                <span>{field.label}</span>
                <input name={field.id} type="password" autoComplete="off" placeholder={placeholder} />
                <small className="field-hint">{hint}</small>
              </label>
            )
          }
          return (
            <label key={field.id}>
              <span>{field.label}</span>
              <input name={field.id} defaultValue={values[field.id] || ''} autoComplete="off" placeholder={field.placeholder} />
              <small className="field-hint">{field.hint}</small>
            </label>
          )
        })}
        <div className="form-actions spread">
          {configured && (
            <span className="push-dialog-tools">
              <button type="button" className="button-danger" onClick={remove} disabled={busy}>
                Remove
              </button>
              <button type="button" className="button-secondary" onClick={sendTest} disabled={busy}>
                {testText}
              </button>
            </span>
          )}
          <button type="submit" className="button-primary" disabled={pending}>
            {saveText}
          </button>
        </div>
      </form>
    </dialog>
  )
}
