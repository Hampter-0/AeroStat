'use client'

import Link from 'next/link'
import { useRouter } from 'next/navigation'
import { useEffect, useState, useTransition, type ChangeEvent, type FormEvent } from 'react'
import { addFirstService, checkSetupCode, createOwner, saveEmail, saveSite, saveWebhooks, type StepResult } from '@/app/manage/setup/actions'
import LoginHeading from '@/components/manage/LoginHeading'
import PasswordInput from '@/components/manage/PasswordInput'
import { useToast } from '@/components/manage/toast/Toasts'
import { THEMES } from '@/lib/theme-colors'

const STEPS = ['code', 'account', 'site', 'email', 'alerts', 'service']

export type SetupStep = 'code' | 'account' | 'site' | 'email' | 'alerts' | 'service' | 'done'

function Progress({ step }: { step: SetupStep }) {
  const index = STEPS.indexOf(step)
  if (index === -1) {
    return null
  }
  return (
    <div className="setup-progress" aria-label={'Step ' + (index + 1) + ' of ' + STEPS.length}>
      {STEPS.map(function (name, position) {
        let className = 'setup-progress-dot'
        if (position < index) {
          className = 'setup-progress-dot done'
        } else if (position === index) {
          className = 'setup-progress-dot current'
        }
        return <span key={name} className={className} />
      })}
    </div>
  )
}

function SkipButton({ onClick, disabled }: { onClick: () => void; disabled: boolean }) {
  return (
    <button type="button" className="button-soft" onClick={onClick} disabled={disabled}>
      Skip for now
    </button>
  )
}

function fillOrigin(node: HTMLInputElement | null) {
  if (node && node.value === '') {
    node.value = window.location.origin
  }
}

function fillTimezone(node: HTMLSelectElement | null) {
  if (node && node.dataset.filled !== 'true') {
    node.dataset.filled = 'true'
    const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
    for (const option of node.options) {
      if (option.value === zone) {
        node.value = zone
      }
    }
  }
}

export default function SetupWizard({
  start,
  siteName,
  ownerEmail,
  timezones,
}: {
  start: SetupStep
  siteName: string
  ownerEmail: string
  timezones: string[]
}) {
  const router = useRouter()
  const show = useToast()
  const [step, setStep] = useState<SetupStep>(start)
  const [code, setCode] = useState('')
  const [email, setEmail] = useState(ownerEmail)
  const [pending, startStep] = useTransition()
  const [logoUrl, setLogoUrl] = useState<string | null>(null)
  const [emailSaved, setEmailSaved] = useState(false)
  const [alertsSaved, setAlertsSaved] = useState(false)

  useEffect(
    function () {
      return function () {
        if (logoUrl) {
          URL.revokeObjectURL(logoUrl)
        }
      }
    },
    [logoUrl],
  )

  function go(next: SetupStep) {
    setStep(next)
    router.replace('/manage/setup?step=' + next, { scroll: true })
  }

  function run(action: () => Promise<StepResult>, after: (result: StepResult) => void) {
    startStep(async function () {
      const result = await action()
      if (result.error) {
        show(result.error, 'error')
        return
      }
      if (result.success) {
        show(result.success, 'success')
      }
      after(result)
    })
  }

  function submitCode(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const value = String(new FormData(event.currentTarget).get('code') || '').trim()
    run(
      function () {
        return checkSetupCode(value)
      },
      function () {
        setCode(value)
        setStep('account')
      },
    )
  }

  function submitAccount(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    data.set('code', code)
    setEmail(String(data.get('email') || '').trim())
    run(
      function () {
        return createOwner(data)
      },
      function () {
        go('site')
      },
    )
  }

  function submitSite(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    run(
      function () {
        return saveSite(data)
      },
      function () {
        go('email')
      },
    )
  }

  function submitEmail(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    run(
      function () {
        return saveEmail(data)
      },
      function () {
        setEmailSaved(true)
      },
    )
  }

  function submitAlerts(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    run(
      function () {
        return saveWebhooks(data)
      },
      function () {
        setAlertsSaved(true)
      },
    )
  }

  function submitService(event: FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const data = new FormData(event.currentTarget)
    run(
      function () {
        return addFirstService(data)
      },
      function () {
        go('done')
      },
    )
  }

  function pickLogo(event: ChangeEvent<HTMLInputElement>) {
    const file = event.target.files && event.target.files[0]
    if (file) {
      setLogoUrl(URL.createObjectURL(file))
    } else {
      setLogoUrl(null)
    }
  }

  function toAlerts() {
    go('alerts')
  }

  function toService() {
    go('service')
  }

  function toDone() {
    go('done')
  }

  if (step === 'code') {
    let buttonText = 'Continue'
    if (pending) {
      buttonText = 'Checking…'
    }
    return (
      <>
        <Progress step={step} />
        <LoginHeading title="Set up AeroStatus" subtitle="First, show that this server is yours." />
        <div className="manage-login-card">
          <form key="code" onSubmit={submitCode} className="manage-form">
            <label>
              <span>Setup code</span>
              <input name="code" placeholder="ABCD-EFGH-JKLM" autoComplete="off" spellCheck={false} autoFocus required className="setup-code" />
              <small className="field-hint">AeroStatus printed it in a Welcome box in its logs when it started. Run this on the server, next to docker-compose.yml:</small>
            </label>
            <pre className="setup-command">docker compose logs backend</pre>
            <button type="submit" className="button-primary" disabled={pending}>
              {buttonText}
            </button>
          </form>
        </div>
      </>
    )
  }

  if (step === 'account') {
    let buttonText = 'Create account'
    if (pending) {
      buttonText = 'Creating…'
    }
    return (
      <>
        <Progress step={step} />
        <LoginHeading title="Your account" subtitle="You become the owner. You can add more people later." />
        <div className="manage-login-card">
          <form key="account" onSubmit={submitAccount} className="manage-form">
            <label>
              <span>Username</span>
              <input name="username" autoComplete="username" autoCapitalize="none" spellCheck={false} autoFocus required maxLength={32} />
              <small className="field-hint">Lowercase letters, digits, dots, dashes and underscores.</small>
            </label>
            <label>
              <span>Email</span>
              <input name="email" type="email" autoComplete="email" placeholder="you@example.com" />
              <small className="field-hint">For password resets and notifications. You can add it later too.</small>
            </label>
            <label>
              <span>Password</span>
              <PasswordInput name="password" autoComplete="new-password" placeholder="At least 8 characters" minLength={8} />
            </label>
            <label>
              <span>Repeat password</span>
              <PasswordInput name="confirm" autoComplete="new-password" placeholder="The same password again" minLength={8} />
            </label>
            <button type="submit" className="button-primary" disabled={pending}>
              {buttonText}
            </button>
          </form>
        </div>
      </>
    )
  }

  if (step === 'site') {
    let buttonText = 'Save and continue'
    if (pending) {
      buttonText = 'Saving…'
    }
    return (
      <>
        <Progress step={step} />
        <LoginHeading title="Your status page" subtitle="How it looks to visitors. You can change all of this later." />
        <div className="manage-login-card">
          <form key="site" onSubmit={submitSite} className="manage-form">
            <label>
              <span>Name</span>
              <input name="site_name" defaultValue={siteName} maxLength={60} required autoFocus />
            </label>
            <label>
              <span>Address</span>
              <input ref={fillOrigin} name="public_url" placeholder="https://status.example.com" />
              <small className="field-hint">The address people use to open it. Links in emails and passkeys use it.</small>
            </label>
            <label>
              <span>Timezone</span>
              <select ref={fillTimezone} name="timezone" defaultValue="UTC">
                {timezones.map(function (zone) {
                  return (
                    <option key={zone} value={zone}>
                      {zone.replace(/_/g, ' ')}
                    </option>
                  )
                })}
              </select>
            </label>
            <div className="setup-logo">
              <div className="setup-logo-preview">
                {logoUrl && <img src={logoUrl} alt="Logo preview" />}
                {!logoUrl && <span>Logo</span>}
              </div>
              <label>
                <span>Logo (optional)</span>
                <input name="logo" type="file" accept="image/png,image/jpeg,image/svg+xml,image/webp,image/gif" onChange={pickLogo} />
              </label>
            </div>
            <fieldset className="setup-themes">
              <legend>Theme</legend>
              {THEMES.map(function (theme, index) {
                return (
                  <label key={theme.id} className="setup-theme">
                    <input type="radio" name="theme" value={theme.id} defaultChecked={index === 0} />
                    <span className="setup-theme-swatch" aria-hidden="true">
                      <i style={{ background: theme.light.background }} />
                      <i style={{ background: theme.light.surface }} />
                      <i style={{ background: theme.light.accent }} />
                    </span>
                    <span>{theme.name}</span>
                  </label>
                )
              })}
            </fieldset>
            <button type="submit" className="button-primary" disabled={pending}>
              {buttonText}
            </button>
          </form>
        </div>
      </>
    )
  }

  if (step === 'email') {
    let buttonText = 'Save and send a test'
    if (pending) {
      buttonText = 'Sending…'
    }
    return (
      <>
        <Progress step={step} />
        <LoginHeading title="Email" subtitle="For notifications, password resets and sign-in codes. Any SMTP provider works." />
        <div className="manage-login-card">
          <form key="email" onSubmit={submitEmail} className="manage-form">
            <div className="form-row">
              <label>
                <span>SMTP server</span>
                <input name="host" placeholder="smtp.example.com" required autoFocus />
              </label>
              <label className="setup-port">
                <span>Port</span>
                <input name="port" defaultValue="465" inputMode="numeric" required />
              </label>
            </div>
            <label>
              <span>Encryption</span>
              <select name="encryption" defaultValue="tls">
                <option value="tls">TLS (port 465)</option>
                <option value="starttls">STARTTLS (port 587)</option>
                <option value="none">None</option>
              </select>
            </label>
            <label>
              <span>Username</span>
              <input name="username" autoComplete="off" />
            </label>
            <label>
              <span>Password</span>
              <PasswordInput name="password" autoComplete="new-password" placeholder="SMTP password or API key" optional />
            </label>
            <label>
              <span>From address</span>
              <input name="from_address" type="email" placeholder="status@example.com" required />
            </label>
            <label>
              <span>Send the test to</span>
              <input name="to" type="email" defaultValue={email} required />
            </label>
            <button type="submit" className="button-primary" disabled={pending}>
              {buttonText}
            </button>
          </form>
          <div className="setup-actions">
            {emailSaved && (
              <button type="button" className="button-secondary" onClick={toAlerts} disabled={pending}>
                Continue
              </button>
            )}
            {!emailSaved && <SkipButton onClick={toAlerts} disabled={pending} />}
          </div>
        </div>
      </>
    )
  }

  if (step === 'alerts') {
    let buttonText = 'Save and send a test'
    if (pending) {
      buttonText = 'Sending…'
    }
    return (
      <>
        <Progress step={step} />
        <LoginHeading title="Alerts in chat" subtitle="Get a message in Discord or Slack when a service goes down." />
        <div className="manage-login-card">
          <form key="alerts" onSubmit={submitAlerts} className="manage-form">
            <label>
              <span>Discord webhook URL</span>
              <input name="discord_webhook_url" type="url" placeholder="https://discord.com/api/webhooks/…" autoFocus />
              <small className="field-hint">Channel settings → Integrations → Webhooks → New webhook → Copy URL.</small>
            </label>
            <label>
              <span>Slack webhook URL</span>
              <input name="slack_webhook_url" type="url" placeholder="https://hooks.slack.com/services/…" />
              <small className="field-hint">An Incoming Webhook from your Slack app.</small>
            </label>
            <button type="submit" className="button-primary" disabled={pending}>
              {buttonText}
            </button>
          </form>
          <div className="setup-actions">
            {alertsSaved && (
              <button type="button" className="button-secondary" onClick={toService} disabled={pending}>
                Continue
              </button>
            )}
            {!alertsSaved && <SkipButton onClick={toService} disabled={pending} />}
          </div>
        </div>
      </>
    )
  }

  if (step === 'service') {
    let buttonText = 'Add and finish'
    if (pending) {
      buttonText = 'Adding…'
    }
    return (
      <>
        <Progress step={step} />
        <LoginHeading title="Your first service" subtitle="A website or API to check every minute. Add more kinds of checks later." />
        <div className="manage-login-card">
          <form key="service" onSubmit={submitService} className="manage-form">
            <label>
              <span>Name</span>
              <input name="name" placeholder="Website" maxLength={100} required autoFocus />
            </label>
            <label>
              <span>URL to check</span>
              <input name="url" type="url" placeholder="https://example.com" required />
            </label>
            <button type="submit" className="button-primary" disabled={pending}>
              {buttonText}
            </button>
          </form>
          <div className="setup-actions">
            <SkipButton onClick={toDone} disabled={pending} />
          </div>
        </div>
      </>
    )
  }

  return (
    <>
      <LoginHeading title="AeroStatus is ready" subtitle="Everything you skipped is in the panel under Settings." />
      <div className="manage-login-card setup-done">
        <Link href="/manage" className="button-primary">
          Open the panel
        </Link>
        <Link href="/" className="button-soft">
          View the status page
        </Link>
      </div>
    </>
  )
}
