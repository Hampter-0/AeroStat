'use client'

import { useActionState, useRef, useState, useSyncExternalStore, useTransition } from 'react'
import type { FormState } from '@/app/manage/actions'
import { newCalendar, removeCalendar, saveNotifications, sendTestNotification, toggleChannel } from '@/app/manage/(panel)/settings/actions'
import { Search } from '@/components/icons'
import ChannelDialog from '@/components/manage/settings/ChannelDialog'
import IntegrationCard from '@/components/manage/settings/IntegrationCard'
import CalendarDialog from '@/components/manage/settings/CalendarDialog'
import { CalendarIcon, DiscordIcon, EmailIcon, PushIcon, SlackIcon, WebhookIcon } from '@/components/manage/settings/IntegrationIcons'
import PushChannelDialog from '@/components/manage/settings/PushChannelDialog'
import SecretField from '@/components/manage/settings/SecretField'
import { useResultToast, useToast } from '@/components/manage/toast/Toasts'
import { EVENT_GROUPS, type NotificationSettings } from '@/lib/notifications'
import { PUSH_CHANNELS } from '@/lib/push-channels'
import { useFormSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

const CATEGORIES = [
  { id: 'all', label: 'All' },
  { id: 'chat', label: 'Chat' },
  { id: 'push', label: 'Push' },
  { id: 'webhooks', label: 'Webhooks' },
  { id: 'email', label: 'Email' },
  { id: 'calendar', label: 'Calendar' },
]

function subscribeNothing() {
  return function () {}
}

function browserOrigin() {
  return window.location.origin
}

function serverOrigin() {
  return ''
}

export default function NotificationsForm({ settings, siteName }: { settings: NotificationSettings; siteName: string }) {
  const show = useToast()
  const [state, formAction, pending] = useActionState(saveNotifications, initialState)
  useResultToast(state)
  const { formRef, onSubmit } = useFormSubmit(formAction, state)
  const [testState, testAction, testing] = useActionState(sendTestNotification, initialState)
  useResultToast(testState)
  const [category, setCategory] = useState('all')
  const [query, setQuery] = useState('')
  const [disabled, setDisabled] = useState(settings.disabled_channels || [])
  const [busy, startBusy] = useTransition()
  const discordRef = useRef<HTMLDialogElement>(null)
  const slackRef = useRef<HTMLDialogElement>(null)
  const webhookRef = useRef<HTMLDialogElement>(null)
  const calendarRef = useRef<HTMLDialogElement>(null)
  const origin = useSyncExternalStore(subscribeNothing, browserOrigin, serverOrigin)
  const pushRefs = useRef<Record<string, HTMLDialogElement | null>>({})
  const pushViews = settings.push || []

  let addressText = 'Messages have no links yet. Set the status page address under Settings → General.'
  if (settings.public_url) {
    addressText = 'Messages link to ' + settings.public_url + '. Change it under Settings → General.'
  }

  let calendarAddress: string | null = null
  if (settings.calendar_token) {
    let base = origin
    if (settings.public_url) {
      base = settings.public_url.replace(/\/+$/, '')
    }
    calendarAddress = base + '/calendar/' + settings.calendar_token + '.ics'
  }

  function toggleCalendar(_id: string, on: boolean) {
    startBusy(async function () {
      let result
      if (on) {
        result = await newCalendar()
      } else {
        result = await removeCalendar()
      }
      if (result.error) {
        show(result.error, 'error')
        return
      }
      show(result.success || 'Saved', 'success')
      if (on && calendarRef.current) {
        calendarRef.current.showModal()
      }
    })
  }

  function closeCalendar() {
    if (calendarRef.current && calendarRef.current.open) {
      calendarRef.current.close()
    }
  }

  function toggle(id: string, on: boolean) {
    startBusy(async function () {
      const result = await toggleChannel(id, on)
      if (result.error) {
        show(result.error, 'error')
        return
      }
      if (on) {
        setDisabled(
          disabled.filter(function (item) {
            return item !== id
          }),
        )
      } else {
        setDisabled(disabled.concat([id]))
      }
      show(result.success || 'Saved', 'success')
    })
  }

  function openDialog(id: string) {
    const pushDialog = pushRefs.current[id]
    if (pushDialog) {
      pushDialog.showModal()
      return
    }
    let dialog = discordRef.current
    if (id === 'slack') {
      dialog = slackRef.current
    } else if (id === 'webhook') {
      dialog = webhookRef.current
    }
    if (dialog) {
      dialog.showModal()
    }
  }

  function closeAll() {
    for (const dialog of [discordRef.current, slackRef.current, webhookRef.current].concat(Object.values(pushRefs.current))) {
      if (dialog && dialog.open) {
        dialog.close()
      }
    }
  }

  function submit(event: React.FormEvent<HTMLFormElement>) {
    closeAll()
    onSubmit(event)
  }

  function changeQuery(event: React.ChangeEvent<HTMLInputElement>) {
    setQuery(event.target.value)
  }

  const cards = [
    {
      id: 'discord',
      category: 'chat',
      icon: <DiscordIcon />,
      iconClass: 'is-discord',
      name: 'Discord',
      description: 'Post messages in a Discord channel when a service goes down, an incident is posted or maintenance starts.',
      configured: settings.discord_configured,
      configureText: 'Configure webhook',
    },
    {
      id: 'slack',
      category: 'chat',
      icon: <SlackIcon />,
      iconClass: 'is-slack',
      name: 'Slack',
      description: 'Send the same messages to a Slack channel through an incoming webhook.',
      configured: settings.slack_configured === true,
      configureText: 'Configure webhook',
    },
  ]
  for (const channel of PUSH_CHANNELS) {
    const view = pushViews.find(function (item) {
      return item.kind === channel.kind
    })
    cards.push({
      id: channel.kind,
      category: channel.category,
      icon: <PushIcon kind={channel.kind} />,
      iconClass: 'is-' + channel.kind,
      name: channel.name,
      description: channel.description,
      configured: view !== undefined && view.configured,
      configureText: 'Configure',
    })
  }
  cards.push(
    {
      id: 'webhook',
      category: 'webhooks',
      icon: <WebhookIcon />,
      iconClass: 'is-webhook',
      name: 'Your own webhook',
      description: 'A POST with JSON for every event, for your own scripts or tools like n8n. Signed with HMAC-SHA256 when you set a secret.',
      configured: settings.webhook_configured === true,
      configureText: 'Configure webhook',
    },
  )

  const needle = query.trim().toLowerCase()
  function matches(name: string, description: string, cardCategory: string): boolean {
    const inCategory = category === 'all' || category === cardCategory
    const found = needle === '' || (name + ' ' + description).toLowerCase().includes(needle)
    return inCategory && found
  }
  const emailDescription = 'Everyone picks their own email notifications on their Profile. The switch only turns off these notification emails. Sign-in codes and password resets are always sent. Set up the mail server under Settings → Email.'
  const showEmail = matches('Email', emailDescription, 'email')
  const calendarDescription = 'Planned maintenance in Google Calendar, Outlook or Apple Calendar for your team. Add the address once and changes show up by themselves.'
  const showCalendar = matches('Calendar', calendarDescription, 'calendar')
  const shownCards = cards.filter(function (card) {
    return matches(card.name, card.description, card.category)
  })

  let saveText = 'Save'
  if (pending) {
    saveText = 'Saving…'
  }
  let testText = 'Send test message'
  if (testing) {
    testText = 'Sending…'
  }

  return (
    <>
      <form ref={formRef} action={formAction} onSubmit={submit} className="manage-form">
        <div className="integrations-toolbar">
          <label className="activity-search">
            <Search />
            <input value={query} onChange={changeQuery} placeholder="Search integrations…" aria-label="Search integrations" />
          </label>
          <nav className="delivery-filters" aria-label="Category">
            {CATEGORIES.map(function (option) {
              let className = 'delivery-filter'
              if (option.id === category) {
                className = className + ' active'
              }
              function pick() {
                setCategory(option.id)
              }
              return (
                <button type="button" className={className} onClick={pick} key={option.id}>
                  {option.label}
                </button>
              )
            })}
          </nav>
        </div>

        <div className="integration-grid">
          {shownCards.map(function (card) {
            return (
              <IntegrationCard
                id={card.id}
                icon={card.icon}
                iconClass={card.iconClass}
                name={card.name}
                description={card.description}
                configured={card.configured}
                enabled={!disabled.includes(card.id)}
                configureText={card.configureText}
                onToggle={toggle}
                onConfigure={function () {
                  openDialog(card.id)
                }}
                busy={busy}
                key={card.id}
              />
            )
          })}
          {showEmail && (
            <IntegrationCard
              id="email"
              icon={<EmailIcon />}
              iconClass="is-email"
              name="Email"
              description={emailDescription}
              configured={settings.email_configured === true}
              enabled={!disabled.includes('email')}
              configureText="Configure mail"
              href="/manage/settings?tab=email"
              onToggle={toggle}
              busy={busy}
            />
          )}
          {showCalendar && (
            <IntegrationCard
              id="calendar"
              icon={<CalendarIcon />}
              iconClass="is-calendar"
              name="Calendar"
              description={calendarDescription}
              configured={true}
              enabled={calendarAddress !== null}
              configureText="Get address"
              onToggle={toggleCalendar}
              onConfigure={function () {
                if (calendarRef.current) {
                  calendarRef.current.showModal()
                }
              }}
              busy={busy}
            />
          )}
          {shownCards.length === 0 && !showEmail && !showCalendar && <p className="manage-empty">No integrations match your search.</p>}
        </div>
        <p className="field-hint notification-address">{addressText}</p>

        <ChannelDialog dialogRef={discordRef} title="Discord" intro="Server settings → Integrations → Webhooks → New Webhook → Copy Webhook URL." onClose={closeAll} saveText={saveText} pending={pending}>
          <SecretField
            name="discord_webhook_url"
            label="Discord webhook URL"
            placeholder="https://discord.com/api/webhooks/…"
            hint="Paste the webhook URL of the channel."
            saved={settings.discord_configured}
            savedText={'A webhook is saved (' + settings.discord_hint + '). Paste a new URL to replace it.'}
            removeLabel="Remove the Discord webhook"
            removeHint="Stop sending messages to Discord."
          />
        </ChannelDialog>

        <ChannelDialog dialogRef={slackRef} title="Slack" intro="Create a Slack app with Incoming Webhooks turned on, add a webhook to your channel and copy its URL." onClose={closeAll} saveText={saveText} pending={pending}>
          <SecretField
            name="slack_webhook_url"
            label="Slack webhook URL"
            placeholder="https://hooks.slack.com/services/…"
            hint="Paste the incoming webhook URL."
            saved={settings.slack_configured === true}
            savedText={'A webhook is saved (' + settings.slack_hint + '). Paste a new URL to replace it.'}
            removeLabel="Remove the Slack webhook"
            removeHint="Stop sending messages to Slack."
          />
        </ChannelDialog>

        <ChannelDialog dialogRef={webhookRef} title="Your own webhook" intro="Gets a POST with JSON for every event below, for your own scripts or tools like n8n." onClose={closeAll} saveText={saveText} pending={pending}>
          <SecretField
            name="webhook_url"
            label="Webhook URL"
            placeholder="https://example.com/hooks/aerostatus"
            hint="The address that gets the POST requests."
            saved={settings.webhook_configured === true}
            savedText={'Messages go to ' + settings.webhook_hint + '. Paste a new URL to replace it.'}
            removeLabel="Remove the webhook"
            removeHint="Stop sending messages to your webhook."
          />
          <SecretField
            name="webhook_secret"
            label="Webhook secret (optional)"
            placeholder="A long random text"
            hint="Signs each request: the X-AeroStatus-Signature header holds sha256= and the HMAC-SHA256 of the body."
            saved={settings.webhook_secret_set === true}
            savedText="A secret is saved. Type a new one to replace it."
            removeLabel="Remove the secret"
            removeHint="Send webhook requests without a signature."
          />
        </ChannelDialog>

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

      <form action={testAction} className="notification-test">
        <span>Check that messages arrive on every channel that is on, and by email to you.</span>
        <button type="submit" className="button-secondary" disabled={testing}>
          {testText}
        </button>
      </form>

      <CalendarDialog dialogRef={calendarRef} address={calendarAddress} siteName={siteName} hiddenServices={settings.calendar_hidden_services === true} onClose={closeCalendar} />

      {PUSH_CHANNELS.map(function (channel) {
        function keep(node: HTMLDialogElement | null) {
          pushRefs.current[channel.kind] = node
        }
        function close() {
          const dialog = pushRefs.current[channel.kind]
          if (dialog && dialog.open) {
            dialog.close()
          }
        }
        const view = pushViews.find(function (item) {
          return item.kind === channel.kind
        })
        return <PushChannelDialog dialogRef={keep} channel={channel} view={view} onClose={close} key={channel.kind} />
      })}
    </>
  )
}
