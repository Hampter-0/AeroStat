'use client'

import { useActionState, useEffect, useRef, useState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { saveStatusPage } from '@/app/manage/(panel)/status-pages/actions'
import Panel from '@/components/manage/Panel'
import PasswordInput from '@/components/manage/PasswordInput'
import ServicePicker, { type PickerService } from '@/components/manage/ServicePicker'
import ColorPicker from '@/components/manage/settings/ColorPicker'
import { useResultToast } from '@/components/manage/toast/Toasts'
import { NOTICE_KINDS } from '@/lib/notices'
import type { StatusPageDetail } from '@/lib/status-pages'
import { findTheme, THEMES } from '@/lib/theme-colors'
import { useKeepValuesSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }

const NEW_PAGE: StatusPageDetail = {
  id: 0,
  name: '',
  slug: '',
  domain: null,
  address: null,
  description: null,
  contact_url: null,
  theme: null,
  primary_color: null,
  hidden_notices: [],
  subscribe_email: false,
  private: false,
  has_password: false,
  services: [],
  logo_version: null,
  favicon_version: null,
}

export default function StatusPageForm({
  page,
  services,
  readOnly,
}: {
  page: StatusPageDetail | null
  services: PickerService[] | null
  readOnly: boolean
}) {
  const [state, formAction, pending] = useActionState(saveStatusPage, initialState)
  const onSubmit = useKeepValuesSubmit(formAction)
  useResultToast(state)

  const start = page || NEW_PAGE
  const [theme, setTheme] = useState(start.theme || '')
  const [ownAccent, setOwnAccent] = useState(start.primary_color !== null)
  const [accent, setAccent] = useState(start.primary_color || findTheme(start.theme || '').light.accent)

  const passwordRef = useRef<HTMLInputElement>(null)

  useEffect(
    function () {
      if (state.success && passwordRef.current) {
        passwordRef.current.value = ''
      }
    },
    [state],
  )

  function pickTheme(event: React.ChangeEvent<HTMLSelectElement>) {
    setTheme(event.target.value)
  }

  function toggleAccent(event: React.ChangeEvent<HTMLInputElement>) {
    setOwnAccent(event.target.checked)
  }

  let id = ''
  let saveText = 'Add status page'
  if (page) {
    id = String(page.id)
    saveText = 'Save'
  }
  if (pending) {
    saveText = 'Saving…'
  }
  let passwordHolder = 'At least 6 characters'
  let passwordHint = 'Visitors enter this once. A cookie keeps them in for 30 days.'
  if (start.has_password) {
    passwordHolder = 'Leave empty to keep the current password'
    passwordHint = 'A new password logs out everyone who entered the old one.'
  }

  return (
    <form action={formAction} onSubmit={onSubmit} className="manage-form status-page-form">
      <input type="hidden" name="id" value={id} />
      <fieldset className="status-page-fields" disabled={readOnly}>
        <Panel title="General">
          <label>
            <span>Name</span>
            <input name="name" defaultValue={start.name} required maxLength={60} placeholder="Webshop status" />
            <small className="field-hint">Shown in the header, the browser tab and emails to its subscribers.</small>
          </label>
          <div className="form-row">
            <label>
              <span>Path</span>
              <input name="slug" defaultValue={start.slug} maxLength={50} pattern="[a-z0-9]+(-[a-z0-9]+)*" placeholder="Made from the name" />
              <small className="field-hint">The page opens at /s/ and this path on your main status page.</small>
            </label>
            <label>
              <span>Domain</span>
              <input name="domain" defaultValue={start.domain || ''} maxLength={260} placeholder="Optional, like status.shop.com" />
              <small className="field-hint">Point the domain to the same server and proxy it to AeroStatus, like your main domain.</small>
            </label>
          </div>
          <label>
            <span>Description</span>
            <textarea name="description" rows={2} maxLength={200} defaultValue={start.description || ''} placeholder="Optional" />
            <small className="field-hint">Shown under the link when someone shares the page.</small>
          </label>
          <label>
            <span>Contact link</span>
            <input name="contact_url" defaultValue={start.contact_url || ''} placeholder="https://example.com/contact" />
            <small className="field-hint">A web page or a mailto: address. Leave empty to hide the Contact link.</small>
          </label>
        </Panel>

        <Panel title="Services" intro="Only these services are on the page, with the incidents and maintenance that affect them.">
          {services && services.length > 0 && (
            <>
              <input type="hidden" name="services_form" value="1" />
              <ServicePicker services={services} selected={start.services} legend="On this page" name="services" />
            </>
          )}
          {services && services.length === 0 && <p className="field-hint">There are no services yet.</p>}
          {!services && <p className="field-hint">You can’t see the services, so they stay as they are.</p>}
        </Panel>

        <Panel title="Look">
          <label>
            <span>Theme</span>
            <select name="theme" value={theme} onChange={pickTheme}>
              <option value="">Same as the main status page</option>
              {THEMES.map(function (option) {
                return (
                  <option value={option.id} key={option.id}>
                    {option.name}
                  </option>
                )
              })}
            </select>
          </label>
          <label className="check-row hint-row">
            <input type="checkbox" name="own_accent" checked={ownAccent} onChange={toggleAccent} />
            <span>
              <strong>Own accent colour</strong>
              <small>For buttons and links on this page.</small>
            </span>
          </label>
          {ownAccent && (
            <div className="status-page-accent">
              <ColorPicker value={accent} fallback="#1678c2" onChange={setAccent} label="Accent colour" />
              <code>{accent}</code>
              <input type="hidden" name="primary_color" value={accent} />
            </div>
          )}
        </Panel>

        <Panel title="Notices" intro="The cards at the top of the page. A hidden notice only leaves out the card.">
          <div className="permission-grid">
            {NOTICE_KINDS.map(function (kind) {
              return (
                <label className="check-row hint-row" key={kind.id}>
                  <input type="checkbox" name="show_notice" value={kind.id} defaultChecked={!start.hidden_notices.includes(kind.id)} />
                  <span>
                    <strong>{kind.label}</strong>
                    <small>{kind.hint}</small>
                  </span>
                </label>
              )
            })}
          </div>
        </Panel>

        <Panel title="Visitors">
          <label className="check-row hint-row">
            <input type="checkbox" name="subscribe_email" defaultChecked={start.subscribe_email} />
            <span>
              <strong>Updates by email</strong>
              <small>Visitors can sign up for updates about the services on this page. Needs email and the status page address in Settings.</small>
            </span>
          </label>
          <label className="check-row hint-row">
            <input type="checkbox" name="private" defaultChecked={start.private} />
            <span>
              <strong>Ask visitors for a password</strong>
              <small>The page, its API, badges and share images only open with the password. Updates by email are off while the page is private.</small>
            </span>
          </label>
          <label>
            <span>Password</span>
            <PasswordInput name="password" autoComplete="new-password" placeholder={passwordHolder} inputRef={passwordRef} optional />
            <small className="field-hint">{passwordHint}</small>
          </label>
        </Panel>
      </fieldset>
      {!readOnly && (
        <div className="form-actions">
          <button type="submit" className="button-primary" disabled={pending}>
            {saveText}
          </button>
        </div>
      )}
    </form>
  )
}
