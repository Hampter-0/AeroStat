'use client'

import { useActionState, useRef, useState, useTransition } from 'react'
import { Mail, X } from '@/components/icons'
import { loadSubscribeChoices, subscribe, type SubscribeChoice, type SubscribeState } from '@/app/(public)/subscribe/actions'

const initialState: SubscribeState = { error: null, sentTo: null }

export default function SubscribeButton() {
  const dialogRef = useRef<HTMLDialogElement>(null)
  const [choices, setChoices] = useState<SubscribeChoice[] | null>(null)
  const [scope, setScope] = useState('all')
  const [loading, startLoading] = useTransition()
  const [formKey, setFormKey] = useState(0)
  const [state, formAction, pending] = useActionState(subscribe, initialState)
  const [shownState, setShownState] = useState(state)
  const [sentTo, setSentTo] = useState<string | null>(null)

  if (state !== shownState) {
    setShownState(state)
    setSentTo(state.sentTo)
  }

  function open() {
    dialogRef.current?.showModal()
    if (choices === null) {
      startLoading(async function () {
        const loaded = await loadSubscribeChoices()
        if (loaded) {
          setChoices(loaded)
        } else {
          setChoices([])
        }
      })
    }
  }

  function close() {
    dialogRef.current?.close()
  }

  function onClosed() {
    if (sentTo) {
      setSentTo(null)
      setScope('all')
      setFormKey(formKey + 1)
    }
  }

  function onBackdrop(event: React.MouseEvent<HTMLDialogElement>) {
    if (event.target === dialogRef.current) {
      close()
    }
  }

  function onScope(event: React.ChangeEvent<HTMLInputElement>) {
    setScope(event.target.value)
  }

  let picker = null
  if (choices && choices.length > 1) {
    picker = (
      <fieldset className="subscribe-scope">
        <legend>What do you want to hear about?</legend>
        <label className="subscribe-option">
          <input type="radio" name="scope" value="all" checked={scope === 'all'} onChange={onScope} />
          <span>Everything</span>
        </label>
        <label className="subscribe-option">
          <input type="radio" name="scope" value="some" checked={scope === 'some'} onChange={onScope} />
          <span>Only these parts:</span>
        </label>
        <div className="subscribe-groups">
          {choices.map(function (choice) {
            return (
              <label className="subscribe-option" key={choice.id}>
                <input type="checkbox" name="groups" value={choice.id} disabled={scope !== 'some'} />
                <span>{choice.name}</span>
              </label>
            )
          })}
        </div>
      </fieldset>
    )
  }

  let body = (
    <form action={formAction} className="subscribe-form manage-form" key={formKey}>
      <label>
        <span>Email address</span>
        <input type="email" name="email" required maxLength={254} autoComplete="email" placeholder="you@example.com" />
      </label>
      {loading && <p className="subscribe-loading">Loading the parts of the page…</p>}
      {picker}
      {state.error && !sentTo && (
        <p className="form-error" role="alert">
          {state.error}
        </p>
      )}
      <div className="subscribe-actions">
        <button type="button" className="button-secondary" onClick={close}>
          Close
        </button>
        <button type="submit" className="button-primary" disabled={pending}>
          Subscribe
        </button>
      </div>
    </form>
  )
  if (sentTo) {
    body = (
      <div className="subscribe-form">
        <div className="subscribe-sent" role="status">
          <Mail />
          <div>
            <strong>Check your inbox</strong>
            <p>
              We sent a link to {sentTo}. Click it to confirm. Nothing is sent until you do. The link works for 7 days.
            </p>
          </div>
        </div>
        <div className="subscribe-actions">
          <button type="button" className="button-primary" onClick={close}>
            Done
          </button>
        </div>
      </div>
    )
  }

  return (
    <>
      <button type="button" className="subscribe-button" onClick={open} aria-label="Updates by email">
        <Mail />
        <span>Updates by email</span>
      </button>
      <dialog ref={dialogRef} className="activity-dialog subscribe-dialog" aria-label="Status updates by email" onClick={onBackdrop} onClose={onClosed}>
        <div className="activity-dialog-head">
          <div>
            <h2>Status updates by email</h2>
            <p>We email you when we post an outage or planned maintenance. You confirm with a link first, and every update email has a link to stop them.</p>
          </div>
          <button type="button" className="icon-button" onClick={close} aria-label="Close">
            <X />
          </button>
        </div>
        {body}
      </dialog>
    </>
  )
}
