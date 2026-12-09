'use client'

import { useState } from 'react'
import SettingsForm from '@/components/manage/settings/SettingsForm'

const PROVIDERS = [
  { id: '', label: 'Off' },
  { id: 'plausible', label: 'Plausible' },
  { id: 'umami', label: 'Umami' },
  { id: 'matomo', label: 'Matomo' },
  { id: 'google', label: 'Google Analytics' },
]

export default function AnalyticsForm({ provider, id, url }: { provider: string; id: string; url: string }) {
  const [picked, setPicked] = useState(provider)

  function pick(event: React.ChangeEvent<HTMLSelectElement>) {
    setPicked(event.target.value)
  }

  let idLabel = 'Domain'
  let idPlaceholder = 'status.example.com'
  let idHint = 'The domain of the site as you added it in Plausible.'
  let urlLabel = 'Your own server (optional)'
  let urlPlaceholder = 'https://plausible.io'
  let urlHint = 'Leave empty for plausible.io.'
  let urlRequired = false
  if (picked === 'umami') {
    idLabel = 'Website ID'
    idPlaceholder = '94db1cb1-74f4-4a40-ad6c-962362670409'
    idHint = 'Settings → Websites → Edit in Umami.'
    urlLabel = 'Umami address'
    urlPlaceholder = 'https://cloud.umami.is'
    urlHint = 'Where your Umami runs. For Umami Cloud this is https://cloud.umami.is.'
    urlRequired = true
  } else if (picked === 'matomo') {
    idLabel = 'Site ID'
    idPlaceholder = '1'
    idHint = 'Administration → Websites → Manage in Matomo.'
    urlLabel = 'Matomo address'
    urlPlaceholder = 'https://matomo.example.com'
    urlHint = 'Where your Matomo runs.'
    urlRequired = true
  } else if (picked === 'google') {
    idLabel = 'Measurement ID'
    idPlaceholder = 'G-XXXXXXXXXX'
    idHint = 'Admin → Data streams in Google Analytics.'
  }

  return (
    <SettingsForm>
      <label>
        <span>Tool</span>
        <select name="analytics_provider" defaultValue={provider} onChange={pick}>
          {PROVIDERS.map(function (option) {
            return (
              <option value={option.id} key={option.id}>
                {option.label}
              </option>
            )
          })}
        </select>
        <small className="field-hint">Counts visitors of the status page. The panel is never tracked. Check if your visitors need a cookie notice for the tool you pick.</small>
      </label>
      {picked === '' && (
        <>
          <input type="hidden" name="analytics_id" value="" />
          <input type="hidden" name="analytics_url" value="" />
        </>
      )}
      {picked !== '' && (
        <label>
          <span>{idLabel}</span>
          <input key={'analytics_id-' + picked} name="analytics_id" defaultValue={id} required maxLength={100} placeholder={idPlaceholder} autoComplete="off" />
          <small className="field-hint">{idHint}</small>
        </label>
      )}
      {picked === 'google' && <input type="hidden" name="analytics_url" value="" />}
      {picked !== '' && picked !== 'google' && (
        <label>
          <span>{urlLabel}</span>
          <input key={'analytics_url-' + picked} name="analytics_url" defaultValue={url} required={urlRequired} placeholder={urlPlaceholder} autoComplete="off" />
          <small className="field-hint">{urlHint}</small>
        </label>
      )}
    </SettingsForm>
  )
}
