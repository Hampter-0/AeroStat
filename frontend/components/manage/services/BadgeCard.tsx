'use client'

import { useState } from 'react'
import { Copy, ExternalLink } from '@/components/icons'
import { useToast } from '@/components/manage/toast/Toasts'

function copyWithSelection(text: string): boolean {
  const field = document.createElement('textarea')
  field.value = text
  field.setAttribute('readonly', '')
  field.style.position = 'fixed'
  field.style.opacity = '0'
  document.body.appendChild(field)
  field.select()
  let copied = false
  try {
    copied = document.execCommand('copy')
  } catch {
    copied = false
  }
  document.body.removeChild(field)
  return copied
}

export function CopyField({ label, value }: { label: string; value: string }) {
  const showToast = useToast()

  async function copy() {
    let copied = false
    if (navigator.clipboard) {
      try {
        await navigator.clipboard.writeText(value)
        copied = true
      } catch {
        copied = false
      }
    }
    if (!copied) {
      copied = copyWithSelection(value)
    }
    if (copied) {
      showToast(label + ' copied')
    } else {
      showToast('Could not copy. Select the text and copy it yourself.', 'error')
    }
  }

  return (
    <div className="copy-field">
      <span className="copy-field-label">{label}</span>
      <div className="copy-field-row">
        <code>{value}</code>
        <button type="button" className="copy-field-button" onClick={copy} aria-label={'Copy ' + label} title={'Copy ' + label}>
          <Copy />
        </button>
      </div>
    </div>
  )
}

const BADGE_TYPES = [
  { id: 'status', label: 'Status' },
  { id: 'uptime', label: 'Uptime' },
  { id: 'response', label: 'Response time' },
  { id: 'cert', label: 'Certificate' },
]

const BADGE_PERIODS = [
  { id: '1d', label: 'Last day' },
  { id: '7d', label: 'Last 7 days' },
  { id: '30d', label: 'Last 30 days' },
  { id: '90d', label: 'Last 90 days' },
]

const BADGE_STYLES = [
  { id: 'flat', label: 'Flat' },
  { id: 'flat-square', label: 'Flat square' },
  { id: 'for-the-badge', label: 'For the badge' },
]

export default function BadgeCard({
  serviceId,
  serviceName,
  baseUrl,
  hidden,
  hasCert,
}: {
  serviceId: string
  serviceName: string
  baseUrl: string
  hidden: boolean
  hasCert: boolean
}) {
  const [label, setLabel] = useState('')
  const [kind, setKind] = useState('status')
  const [period, setPeriod] = useState('7d')
  const [style, setStyle] = useState('flat')

  function changeLabel(event: React.ChangeEvent<HTMLInputElement>) {
    setLabel(event.target.value.slice(0, 40))
  }

  function changeKind(event: React.ChangeEvent<HTMLSelectElement>) {
    setKind(event.target.value)
  }

  function changePeriod(event: React.ChangeEvent<HTMLSelectElement>) {
    setPeriod(event.target.value)
  }

  function changeStyle(event: React.ChangeEvent<HTMLSelectElement>) {
    setStyle(event.target.value)
  }

  const types = BADGE_TYPES.filter(function (option) {
    return option.id !== 'cert' || hasCert
  })

  const query = 'service=' + encodeURIComponent(serviceId)
  let badgeQuery = query
  if (kind !== 'status') {
    badgeQuery = badgeQuery + '&type=' + kind
  }
  if (kind === 'uptime' && period !== '7d') {
    badgeQuery = badgeQuery + '&period=' + period
  }
  if (style !== 'flat') {
    badgeQuery = badgeQuery + '&style=' + style
  }
  if (label.trim() !== '') {
    badgeQuery = badgeQuery + '&label=' + encodeURIComponent(label.trim())
  }
  let placeholder = serviceName
  if (kind === 'uptime') {
    placeholder = 'uptime ' + period
  } else if (kind === 'response') {
    placeholder = 'response'
  } else if (kind === 'cert') {
    placeholder = 'certificate'
  }
  const badgePath = '/api/badge?' + badgeQuery
  const badgeUrl = baseUrl + badgePath
  const statusUrl = baseUrl + '/api/status?' + query
  let alt = serviceName
  if (label.trim() !== '') {
    alt = label.trim()
  }
  const markdown = '![' + alt + '](' + badgeUrl + ')'
  const html = '<img src="' + badgeUrl + '" alt="' + alt.replace(/"/g, '&quot;') + '">'

  return (
    <section className="manage-panel badge-card">
      <h2>Badge &amp; API</h2>
      <p className="card-status">
        Show the status of {serviceName} in a README or on your own site, or read it from code.
      </p>

      {hidden && (
        <p className="code-warning">This service is hidden from the status page, so its badge and status API show unknown service.</p>
      )}

      <div className="badge-preview">
        <img src={badgePath} alt={alt + ' badge'} />
      </div>
      <div className="manage-form badge-options">
        <div className="form-row">
          <label>
            <span>Shows</span>
            <select value={kind} onChange={changeKind}>
              {types.map(function (option) {
                return (
                  <option value={option.id} key={option.id}>
                    {option.label}
                  </option>
                )
              })}
            </select>
          </label>
          {kind === 'uptime' && (
            <label>
              <span>Over</span>
              <select value={period} onChange={changePeriod}>
                {BADGE_PERIODS.map(function (option) {
                  return (
                    <option value={option.id} key={option.id}>
                      {option.label}
                    </option>
                  )
                })}
              </select>
            </label>
          )}
          <label>
            <span>Style</span>
            <select value={style} onChange={changeStyle}>
              {BADGE_STYLES.map(function (option) {
                return (
                  <option value={option.id} key={option.id}>
                    {option.label}
                  </option>
                )
              })}
            </select>
          </label>
          <label>
            <span>Label</span>
            <input value={label} onChange={changeLabel} placeholder={placeholder} maxLength={40} />
          </label>
        </div>
      </div>

      <div className="copy-fields">
        <CopyField label="ID" value={serviceId} />
        <CopyField label="Markdown" value={markdown} />
        <CopyField label="HTML" value={html} />
        <CopyField label="Badge URL" value={badgeUrl} />
        <CopyField label="Status API" value={statusUrl} />
      </div>

      <a href={'/api/status?' + query} target="_blank" rel="noreferrer" className="link-button badge-api-link">
        Open the status API <ExternalLink />
      </a>
    </section>
  )
}
