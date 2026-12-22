'use client'

import { PageLink } from '@/components/PageBase'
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
        <h1>Updates are on</h1>
        <p>
          {state.email} gets an email when we post about {chosenText(state.groups)}. Every update email has a link to stop them.
        </p>
        <PageLink href="/" className="button-primary">
          Back to the status page
        </PageLink>
      </section>
    )
  }

  return (
    <section className="subscription-card">
      <span className="subscription-icon">
        <Mail />
      </span>
      <h1>Confirm your email</h1>
      <p>Click the button to start getting updates about outages and maintenance by email.</p>
      {state.error && (
        <p className="form-error" role="alert">
          {state.error}
        </p>
      )}
      <form action={action}>
        <input type="hidden" name="token" value={token} />
        <button type="submit" className="button-primary" disabled={pending}>
          Confirm my email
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
        <h1>Updates are off</h1>
        <p>{email} gets no more updates from us. You can sign up again on the status page at any time.</p>
        <PageLink href="/" className="button-primary">
          Back to the status page
        </PageLink>
      </section>
    )
  }

  return (
    <section className="subscription-card">
      <span className="subscription-icon">
        <Mail />
      </span>
      <h1>Stop email updates?</h1>
      <p>{email} will no longer get emails about outages and maintenance.</p>
      {state.error && (
        <p className="form-error" role="alert">
          {state.error}
        </p>
      )}
      <form action={action}>
        <input type="hidden" name="token" value={token} />
        <button type="submit" className="button-primary" disabled={pending}>
          Stop updates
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
      <PageLink href="/" className="button-primary">
        Back to the status page
      </PageLink>
    </section>
  )
}
