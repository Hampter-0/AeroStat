'use client'

import { useEffect, useRef, useState, useTransition } from 'react'
import { previewEmailLayout, saveEmailSettings } from '@/app/manage/(panel)/system/email-layout-actions'
import { X } from '@/components/icons'
import CodeEditor from '@/components/manage/CodeEditor'
import PasswordInput from '@/components/manage/PasswordInput'
import EmailTest from '@/components/manage/system/EmailTest'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import { useToast } from '@/components/manage/toast/Toasts'
import type { EmailInfo } from '@/lib/email'
import EmailFrame from '@/components/manage/EmailFrame'

export interface EmailLayoutData {
  header: string
  footer: string
  css: string
  default_header: string
  default_footer: string
  default_css: string
  custom: boolean
}

function text(value: string | number | null): string {
  if (value === null) {
    return ''
  }
  return String(value)
}

export default function EmailSettings({ email, layout, defaultTo }: { email: EmailInfo; layout: EmailLayoutData; defaultTo: string }) {
  const show = useToast()
  const confirm = useConfirm()
  const [header, setHeader] = useState(layout.header)
  const [footer, setFooter] = useState(layout.footer)
  const [css, setCss] = useState(layout.css)
  const [html, setHtml] = useState('')
  const [previewError, setPreviewError] = useState('')
  const testRef = useRef<HTMLDialogElement>(null)
  const [saving, startSaving] = useTransition()

  useEffect(
    function () {
      let stale = false
      const timer = setTimeout(async function () {
        const result = await previewEmailLayout(header, footer, css)
        if (stale) {
          return
        }
        if (result.error) {
          setPreviewError(result.error)
        } else {
          setPreviewError('')
          setHtml(result.html)
        }
      }, 400)
      return function () {
        stale = true
        clearTimeout(timer)
      }
    },
    [header, footer, css],
  )

  function openTest() {
    if (testRef.current) {
      testRef.current.showModal()
    }
  }

  function closeTest() {
    if (testRef.current) {
      testRef.current.close()
    }
  }

  function resetLayout() {
    confirm({
      title: 'Reset the email layout?',
      message: 'The header, footer and CSS go back to the default. Nothing is saved until you click Save.',
      confirmText: 'Reset layout',
      danger: true,
    }).then(function (ok) {
      if (ok) {
        setHeader(layout.default_header)
        setFooter(layout.default_footer)
        setCss(layout.default_css)
        show('Layout reset to the default. Click Save to keep it.', 'success')
      }
    })
  }

  function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    const formData = new FormData(event.currentTarget)
    startSaving(async function () {
      const result = await saveEmailSettings(formData)
      if (result.error) {
        show(result.error, 'error')
      } else {
        show('Saved', 'success')
      }
    })
  }

  let sourceText = ''
  if (email.source === 'env') {
    sourceText = 'These settings come from .env. Save to keep them here instead, then you can change them in the panel.'
  } else if (email.source === 'none') {
    sourceText = 'Email is off. Fill in your mail server to turn it on.'
  }

  const hostValue = text(email.host)
  const portValue = text(email.port)
  const usernameValue = text(email.username)
  const fromAddressValue = text(email.from_address)
  const fromNameValue = text(email.from_name)
  const encryptionValue = text(email.encryption) || 'tls'
  let passwordPlaceholder = 'The password of the mail account'
  if (email.password_set) {
    passwordPlaceholder = 'Saved, leave empty to keep it'
  }

  let saveText = 'Save'
  if (saving) {
    saveText = 'Saving…'
  }

  return (
    <section className="manage-panel">
      <dialog ref={testRef} className="activity-dialog integration-dialog" aria-label="Send test email">
        <div className="activity-dialog-head">
          <div>
            <h2>Send test email</h2>
            <p>Sends a test email with the saved settings. Save your changes first.</p>
          </div>
          <button type="button" className="icon-button" onClick={closeTest} aria-label="Close">
            <X />
          </button>
        </div>
        <div className="integration-dialog-body">
          <EmailTest defaultTo={defaultTo} />
        </div>
      </dialog>
      <form className="manage-form email-settings" onSubmit={submit}>
        {sourceText !== '' && <p className="field-hint email-source">{sourceText}</p>}

        <label className="check-row hint-row">
          <input type="checkbox" name="disabled" defaultChecked={email.disabled} />
          <span>
            <strong>Disable mail</strong>
            <small>
              Stops all email, also sign-in codes and password resets. To only stop notification emails, use the switch on the Email
              card under Notifications.
            </small>
          </span>
        </label>

        <div className="field-with-action">
          <label htmlFor="mail-host">Mail host</label>
          <button type="button" className="field-action" onClick={openTest}>
            Send test email
          </button>
          <input id="mail-host" name="host" defaultValue={hostValue} placeholder="mail.example.com" autoComplete="off" />
        </div>

        <label>
          <span>Mail port</span>
          <input name="port" defaultValue={portValue} placeholder="465" inputMode="numeric" />
        </label>

        <label>
          <span>Mail username</span>
          <input name="username" defaultValue={usernameValue} placeholder="noreply@example.com" autoComplete="off" />
        </label>

        <label>
          <span>Mail password</span>
          <PasswordInput name="password" autoComplete="new-password" placeholder={passwordPlaceholder} />
        </label>
        {email.password_set && (
          <label className="check-row hint-row">
            <input type="checkbox" name="remove_password" />
            <span>
              <strong>Remove the password</strong>
              <small>For a mail server that doesn’t need one.</small>
            </span>
          </label>
        )}

        <label>
          <span>Mail encryption</span>
          <select name="encryption" defaultValue={encryptionValue}>
            <option value="tls">TLS (port 465)</option>
            <option value="starttls">STARTTLS (port 587)</option>
            <option value="none">None (port 25)</option>
          </select>
        </label>

        <label>
          <span>Mail from address</span>
          <input name="from_address" type="email" defaultValue={fromAddressValue} placeholder="noreply@example.com" />
        </label>

        <label>
          <span>Mail from name</span>
          <input name="from_name" defaultValue={fromNameValue} placeholder="The site name" />
        </label>

        <div className="templates-grid email-layout-grid">
          <div className="templates-fields">
            <label>
              <span>Header</span>
              <CodeEditor name="header" language="html" label="Email header" value={header} onChange={setHeader} minHeight={280} />
              <small className="field-hint">
                {'Use {{ site }}, {{ logo }}, {{ url }}, {{ year }} and {{ accent }}. {{ css }} adds the CSS below. Every email goes between the header and the footer.'}
              </small>
            </label>
            <label>
              <span>Footer</span>
              <CodeEditor name="footer" language="html" label="Email footer" value={footer} onChange={setFooter} minHeight={160} />
            </label>
            <label>
              <span>CSS</span>
              <CodeEditor name="css" language="css" label="Email CSS" value={css} onChange={setCss} minHeight={280} />
            </label>
          </div>
          <div className="template-preview">
            <span className="template-vars-title">Preview</span>
            {previewError !== '' && <p className="template-preview-error">{previewError}</p>}
            {previewError === '' && html !== '' && (
              <div className="template-email-preview">
                <EmailFrame html={html} title="Email preview" />
              </div>
            )}
          </div>
        </div>

        <div className="form-actions">
          <button type="button" className="button-secondary" onClick={resetLayout}>
            Reset layout to default
          </button>
          <button type="submit" className="button-primary" disabled={saving}>
            {saveText}
          </button>
        </div>
        <p className="config-footnote">{recipientsText(email.recipients)}</p>
      </form>
    </section>
  )
}

function recipientsText(count: number): string {
  if (count === 1) {
    return '1 person gets notifications by email.'
  }
  if (count > 1) {
    return count + ' people get notifications by email.'
  }
  return 'Nobody gets notifications by email yet. Everyone picks theirs on their Profile.'
}
