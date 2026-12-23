'use client'

import { useState } from 'react'
import PasswordInput from '@/components/manage/PasswordInput'
import type { ManageService } from '@/lib/services'

const DEFAULT_LIMIT = '90'

function limitText(value: number | null): string {
  if (value === null) {
    return ''
  }
  return String(value)
}

function LimitField({ name, label, value, unit, min, max, hint }: { name: string; label: string; value: string; unit: string; min: number; max: number; hint: string }) {
  return (
    <label>
      <span>{label}</span>
      <div className="interval-field">
        <input name={name} type="number" min={min} max={max} step={1} defaultValue={value} placeholder="Off" aria-label={label} />
        <span className="interval-suffix">{unit}</span>
      </div>
      <small className="field-hint">{hint}</small>
    </label>
  )
}

/** Limits, extra exporters and sign-in of a server check. `service` is null when it is new or had another type. */
export default function ServerFields({ service }: { service: ManageService | null }) {
  let cpu = DEFAULT_LIMIT
  let memory = DEFAULT_LIMIT
  let disk = DEFAULT_LIMIT
  let temperature = ''
  let extra = ''
  let startAuth = 'none'
  let username = ''
  let hasSecret = false
  let ignoreTls = false
  if (service) {
    cpu = limitText(service.cpu_limit)
    memory = limitText(service.memory_limit)
    disk = limitText(service.disk_limit)
    temperature = limitText(service.temperature_limit)
    extra = service.extra_exporters || ''
    startAuth = service.auth_type
    username = service.auth_username || ''
    hasSecret = service.has_auth_secret
    ignoreTls = service.ignore_tls
  }
  const [authType, setAuthType] = useState(startAuth)

  function changeAuth(event: React.ChangeEvent<HTMLSelectElement>) {
    setAuthType(event.target.value)
  }

  let secretLabel = 'Password'
  let secretPlaceholder = 'The password'
  if (authType === 'bearer') {
    secretLabel = 'Token'
    secretPlaceholder = 'The token, without “Bearer”'
  }
  if (hasSecret && startAuth === authType) {
    secretPlaceholder = 'Saved, leave empty to keep it'
  }

  return (
    <>
      <div className="form-row">
        <LimitField name="cpu_limit" label="Warn when CPU reaches" value={cpu} unit="%" min={1} max={100} hint="After three checks in a row over the limit, so a short peak stays quiet." />
        <LimitField name="memory_limit" label="Warn when memory reaches" value={memory} unit="%" min={1} max={100} hint="Memory that the system can free up right away counts as free." />
      </div>
      <div className="form-row">
        <LimitField name="disk_limit" label="Warn when a disk reaches" value={disk} unit="%" min={1} max={100} hint="Every disk is looked at on its own." />
        <LimitField name="temperature_limit" label="Warn when a drive or GPU reaches" value={temperature} unit="°C" min={20} max={150} hint="Only with an exporter for drives or GPUs below." />
      </div>
      <p className="field-hint">A server over a limit is still up. You get a warning, visitors don&apos;t see it. Empty means no warning.</p>
      <details className="form-more" open={extra !== '' || startAuth !== 'none' || ignoreTls}>
        <summary>Drives, GPUs and sign-in</summary>
        <div className="form-more-body">
          <label>
            <span>More exporters on this server (optional)</span>
            <textarea
              name="extra_exporters"
              rows={3}
              defaultValue={extra}
              maxLength={2000}
              spellCheck={false}
              placeholder={'10.0.0.5:9633\n10.0.0.5:9835'}
              className="code-input"
            />
            <small className="field-hint">
              One address per line, at most 4. Use smartctl_exporter (port 9633) for the health of drives and nvidia_gpu_exporter (port 9835) for GPUs. A drive that says it is failing always gives a warning.
            </small>
          </label>
          <div className="form-row">
            <label>
              <span>Sign-in</span>
              <select name="auth_type" value={authType} onChange={changeAuth}>
                <option value="none">None</option>
                <option value="basic">Basic (username and password)</option>
                <option value="bearer">Bearer token</option>
              </select>
            </label>
            {authType === 'basic' && (
              <label>
                <span>Username</span>
                <input name="auth_username" defaultValue={username} maxLength={200} autoComplete="off" required />
              </label>
            )}
          </div>
          {authType !== 'none' && (
            <label>
              <span>{secretLabel}</span>
              <PasswordInput name="auth_secret" autoComplete="new-password" placeholder={secretPlaceholder} optional />
              <small className="field-hint">Stored encrypted. It is never shown again. Only sent to the host of the first address.</small>
            </label>
          )}
          <label className="check-row hint-row">
            <input type="checkbox" name="ignore_tls" defaultChecked={ignoreTls} />
            <span>
              <strong>Ignore certificate errors</strong>
              <small>For self-signed certificates. The check still fails when nothing answers.</small>
            </span>
          </label>
        </div>
      </details>
    </>
  )
}
