'use client'

import { useActionState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { saveNotifications, sendTestNotification, sendTestSlow } from '@/app/manage/(panel)/settings/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { EVENT_GROUPS, type NotificationSettings } from '@/lib/notifications'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

function SecretField({
  name,
  label,
  placeholder,
  hint,
  saved,
  savedText,
  removeLabel,
  removeHint,
}: {
  name: string
  label: string
  placeholder: string
  hint: string
  saved: boolean
  savedText: string
  removeLabel: string
  removeHint: string
}) {
  let fieldHint = hint
  let fieldPlaceholder = placeholder
  if (saved) {
    fieldHint = savedText
    fieldPlaceholder = 'Saved, leave empty to keep it'
  }
  return (
    <>
      <label>
        <span>{label}</span>
        <input name={name} type="password" autoComplete="off" placeholder={fieldPlaceholder} />
        <small className="field-hint">{fieldHint}</small>
      </label>
      {saved && (
        <label className="check-row hint-row">
          <input type="checkbox" name={'remove_' + name} />
          <span>
            <strong>{removeLabel}</strong>
            <small>{removeHint}</small>
          </span>
        </label>
      )}
    </>
  )
}

export default function NotificationsForm({ settings }: { settings: NotificationSettings }) {
  const [state, formAction, pending] = useActionState(saveNotifications, initialState)
  useResultToast(state)
  const { formRef, onSubmit } = useFormSubmit(formAction, state)
  const [testState, testAction, testing] = useActionState(sendTestNotification, initialState)
  useResultToast(testState)
  const [slowState, slowAction, slowTesting] = useActionState(sendTestSlow, initialState)
  useResultToast(slowState)

  let anyChannel = false
  if (settings.discord_configured || settings.slack_configured || settings.webhook_configured) {
    anyChannel = true
  }

  let addressText = 'Messages have no links yet. Set the status page address under Settings → General.'
  if (settings.public_url) {
    addressText = 'Messages link to ' + settings.public_url + '. Change it under Settings → General.'
  }

  let saveText = 'Save'
  if (pending) {
    saveText = 'Saving…'
  }
  let testText = 'Send test message'
  if (testing) {
    testText = 'Sending…'
  }
  let slowText = 'Send test'
  if (slowTesting) {
    slowText = 'Sending…'
  }

  return (
    <>
      <form ref={formRef} action={formAction} onSubmit={onSubmit} className="manage-form">
        <SecretField
          name="discord_webhook_url"
          label="Discord webhook URL"
          placeholder="https://discord.com/api/webhooks/…"
          hint="Server settings → Integrations → Webhooks → New Webhook → Copy Webhook URL."
          saved={settings.discord_configured}
          savedText={'A webhook is saved (' + settings.discord_hint + '). Paste a new URL to replace it.'}
          removeLabel="Remove the Discord webhook"
          removeHint="Stop sending messages to Discord."
        />
        <SecretField
          name="slack_webhook_url"
          label="Slack webhook URL"
          placeholder="https://hooks.slack.com/services/…"
          hint="Create a Slack app with Incoming Webhooks turned on, add a webhook to your channel and copy its URL."
          saved={settings.slack_configured === true}
          savedText={'A webhook is saved (' + settings.slack_hint + '). Paste a new URL to replace it.'}
          removeLabel="Remove the Slack webhook"
          removeHint="Stop sending messages to Slack."
        />
        <SecretField
          name="webhook_url"
          label="Your own webhook URL"
          placeholder="https://example.com/hooks/aerostat"
          hint="Gets a POST with JSON for every event below, for your own scripts or tools like n8n."
          saved={settings.webhook_configured === true}
          savedText={'Messages go to ' + settings.webhook_hint + '. Paste a new URL to replace it.'}
          removeLabel="Remove the webhook"
          removeHint="Stop sending messages to your webhook."
        />
        <SecretField
          name="webhook_secret"
          label="Webhook secret (optional)"
          placeholder="A long random text"
          hint="Signs each request: the X-AeroStat-Signature header holds sha256= and the HMAC-SHA256 of the body."
          saved={settings.webhook_secret_set === true}
          savedText="A secret is saved. Type a new one to replace it."
          removeLabel="Remove the secret"
          removeHint="Send webhook requests without a signature."
        />
        <p className="field-hint notification-address">{addressText}</p>

        {EVENT_GROUPS.map(function (group) {
          const events = group.events.filter(function (event) {
            return settings.available_events.includes(event.id)
          })
          if (events.length === 0) {
            return null
          }
          return (
            <fieldset className="notification-group" key={group.title}>
              <legend>{group.title}</legend>
              <div className="permission-grid">
                {events.map(function (event) {
                  return (
                    <label className="check-row hint-row" key={event.id}>
                      <input type="checkbox" name="events" value={event.id} defaultChecked={settings.events.includes(event.id)} />
                      <span>
                        <strong>{event.label}</strong>
                        <small>{event.hint}</small>
                      </span>
                    </label>
                  )
                })}
              </div>
            </fieldset>
          )
        })}

        <div className="form-actions">
          <button type="submit" className="button-primary" disabled={pending}>
            {saveText}
          </button>
        </div>
      </form>

      {anyChannel && (
        <form action={testAction} className="notification-test">
          <span>Check that messages arrive on Discord, Slack and your webhook.</span>
          <button type="submit" className="button-secondary" disabled={testing}>
            {testText}
          </button>
        </form>
      )}

      <form action={slowAction} className="notification-test">
        <span>See how a slow response warning looks on your channels and by email to you.</span>
        <button type="submit" className="button-secondary" disabled={slowTesting}>
          {slowText}
        </button>
      </form>
    </>
  )
}
