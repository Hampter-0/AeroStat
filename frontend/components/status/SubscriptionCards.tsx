'use client'

import Link from 'next/link'
import { useActionState } from 'react'
import { Check, Mail } from '@/components/icons'
import {
  confirmSubscription,
  unsubscribe,
  type ConfirmState,
  type UnsubscribeState,
} from '@/app/(public)/subscribe/actions'

const confirmInitial: ConfirmState = { error: null, email: null, groups: null }
const unsubscribeInitial: UnsubscribeState = { error: null, done: false }

function chosenText(groups: string[] | null): string {
  if (groups === null) {
    return 'everything on this status page'
  }
  return groups.join(', ')
}

export function ConfirmCard({ token }: { token: string }) {
  const [state, action, pending] = useActionState(confirmSubscription, confirmInitial)

  if (state.email) {
    return (
      <section className="subscription-card">
        <span className="subscription-icon done">
          <Check size={22} />
        </span>
        <h1>You are subscribed</h1>
        <p>
          {state.email} gets an email when we post about {chosenText(state.groups)}. Every email has a link to unsubscribe.
        </p>
        <Link href="/" className="button-primary">
          Back to the status page
        </Link>
      </section>
    )
  }

  return (
    <section className="subscription-card">
      <span className="subscription-icon">
        <Mail />
      </span>
      <h1>Confirm your subscription</h1>
      <p>Click the button to start getting updates about outages and maintenance by email.</p>
      {state.error && (
        <p className="form-error" role="alert">
          {state.error}
        </p>
      )}
      <form action={action}>
        <input type="hidden" name="token" value={token} />
        <button type="submit" className="button-primary" disabled={pending}>
          Confirm subscription
        </button>
      </form>
    </section>
  )
}

export function UnsubscribeCard({ token, email }: { token: string; email: string }) {
  const [state, action, pending] = useActionState(unsubscribe, unsubscribeInitial)

  if (state.done) {
    return (
      <section className="subscription-card">
        <span className="subscription-icon done">
          <Check size={22} />
        </span>
        <h1>You are unsubscribed</h1>
        <p>{email} gets no more updates from us. You can subscribe again on the status page at any time.</p>
        <Link href="/" className="button-primary">
          Back to the status page
        </Link>
      </section>
    )
  }

  return (
    <section className="subscription-card">
      <span className="subscription-icon">
        <Mail />
      </span>
      <h1>Unsubscribe from updates?</h1>
      <p>{email} will no longer get emails about outages and maintenance.</p>
      {state.error && (
        <p className="form-error" role="alert">
          {state.error}
        </p>
      )}
      <form action={action}>
        <input type="hidden" name="token" value={token} />
        <button type="submit" className="button-primary" disabled={pending}>
          Unsubscribe
        </button>
      </form>
    </section>
  )
}

export function LinkGoneCard({ title, message }: { title: string; message: string }) {
  return (
    <section className="subscription-card">
      <span className="subscription-icon">
        <Mail />
      </span>
      <h1>{title}</h1>
      <p>{message}</p>
      <Link href="/" className="button-primary">
        Back to the status page
      </Link>
    </section>
  )
}
