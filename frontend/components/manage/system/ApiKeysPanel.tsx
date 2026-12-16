'use client'

import { useActionState, useState, useTransition } from 'react'
import { createApiKey, revokeApiKey, type CreateKeyState } from '@/app/manage/(panel)/system/api-key-actions'
import { useConfirm } from '@/components/manage/confirm/Confirm'
import CopyButton from '@/components/manage/CopyButton'
import Table from '@/components/manage/Table'
import { useErrorToast, useToast } from '@/components/manage/toast/Toasts'
import { KEY_LIFETIMES, KEY_SCOPES, scopeLabels, type ApiKey } from '@/lib/api-keys'
import { formatDateTimeShort } from '@/lib/time'

const initialState: CreateKeyState = { error: null, key: null, scopes: [] }

/** The scrape config for prometheus.yml, pointed at this site. */
function scrapeConfig(origin: string, key: string): string {
  let scheme = 'https'
  let host = origin
  if (origin.startsWith('http://')) {
    scheme = 'http'
    host = origin.slice('http://'.length)
  } else if (origin.startsWith('https://')) {
    host = origin.slice('https://'.length)
  }
  return ['scrape_configs:', '  - job_name: aerostat', '    scheme: ' + scheme, '    metrics_path: /metrics', '    authorization:', '      credentials: ' + key, '    static_configs:', '      - targets: [' + "'" + host + "'" + ']'].join('\n')
}

/** System → API keys: create keys with scopes, list and revoke them. */
export default function ApiKeysPanel({ keys, timezone, now }: { keys: ApiKey[]; timezone: string; now: number }) {
  const show = useToast()
  const confirm = useConfirm()
  const [state, formAction, pending] = useActionState(createApiKey, initialState)
  useErrorToast(state.error)
  const [hidden, setHidden] = useState<string | null>(null)
  const [busy, startBusy] = useTransition()

  let newKey: string | null = null
  if (state.key && state.key !== hidden) {
    newKey = state.key
  }

  function hideKey() {
    setHidden(state.key)
  }

  function revoke(key: ApiKey) {
    confirm({ title: 'Revoke ' + key.name + '?', message: 'Anything that uses this key loses access right away. This cannot be undone.', confirmText: 'Revoke', danger: true }).then(function (ok) {
      if (!ok) {
        return
      }
      startBusy(async function () {
        const result = await revokeApiKey(key.id)
        if (result.error) {
          show(result.error, 'error')
        } else {
          show('Revoked', 'success')
        }
      })
    })
  }

  let buttonText = 'Create key'
  if (pending) {
    buttonText = 'Creating…'
  }
  let countText = keys.length + ' keys'
  if (keys.length === 1) {
    countText = '1 key'
  }

  let config = ''
  let curl = ''
  if (newKey) {
    config = scrapeConfig(window.location.origin, newKey)
    curl = "curl -H 'Authorization: Bearer " + newKey + "' " + window.location.origin + '/api/status'
  }
  const forMetrics = state.scopes.includes('metrics')
  const forStatus = state.scopes.includes('status')

  return (
    <>
      <section className="manage-panel activity-panel">
        <div className="activity-bar">
          <div>
            <h2>API keys</h2>
            <small className="table-count">{countText}. A key can read /metrics, or the status API while the status page is private.</small>
          </div>
        </div>
        <form action={formAction} className="manage-form api-key-form">
          <label>
            <span>Name</span>
            <input name="name" required maxLength={100} placeholder="Prometheus" autoComplete="off" />
          </label>
          <label>
            <span>Expires after</span>
            <select name="expires_days" defaultValue="90">
              {KEY_LIFETIMES.map(function (option) {
                return (
                  <option value={option.value} key={option.label}>
                    {option.label}
                  </option>
                )
              })}
            </select>
          </label>
          <fieldset className="api-key-scopes">
            <legend>Can read</legend>
            {KEY_SCOPES.map(function (scope) {
              return (
                <label className="check-row hint-row" key={scope.value}>
                  <input type="checkbox" name="scopes" value={scope.value} defaultChecked={scope.value === 'metrics'} />
                  <span>
                    <strong>{scope.label}</strong>
                    <small>{scope.hint}</small>
                  </span>
                </label>
              )
            })}
          </fieldset>
          <button type="submit" className="button-primary" disabled={pending}>
            {buttonText}
          </button>
        </form>

        {newKey && (
          <div className="api-key-new">
            <strong>Copy the key now. It is not shown again.</strong>
            <div className="api-key-value">
              <code>{newKey}</code>
              <CopyButton text={newKey} label="Copy key" />
            </div>
            {forMetrics && (
              <>
                <span>Add this to prometheus.yml:</span>
                <pre className="setup-command">{config}</pre>
              </>
            )}
            {forStatus && (
              <>
                <span>Read the status API with it, also while the status page is private:</span>
                <pre className="setup-command">{curl}</pre>
              </>
            )}
            <div className="form-actions">
              <button type="button" className="button-secondary" onClick={hideKey}>
                Done
              </button>
            </div>
          </div>
        )}

        {keys.length === 0 && <p className="manage-empty activity-empty">No API keys yet.</p>}
        {keys.length > 0 && (
          <Table columns={[{ label: 'Name' }, { label: 'Can read' }, { label: 'Created' }, { label: 'Last used' }, { label: 'Expires' }, { label: 'Actions', hidden: true }]} className="api-keys-table" scroll>
            {keys.map(function (key) {
              let by = ''
              if (key.created_by) {
                by = 'By ' + key.created_by
              }
              let used = 'Never'
              if (key.last_used_at) {
                used = formatDateTimeShort(key.last_used_at, timezone)
              }
              let expires = <span className="table-muted">Never</span>
              if (key.expires_at) {
                if (new Date(key.expires_at).getTime() <= now) {
                  expires = <span className="chip muted">Expired</span>
                } else {
                  expires = <span>{formatDateTimeShort(key.expires_at, timezone)}</span>
                }
              }
              function revokeThis() {
                revoke(key)
              }
              return (
                <tr key={key.id}>
                  <td>
                    <div className="backup-made">
                      <strong>{key.name}</strong>
                      <small>
                        <code>{key.prefix}…</code>
                      </small>
                    </div>
                  </td>
                  <td>{scopeLabels(key.scopes)}</td>
                  <td>
                    <div className="backup-made">
                      <span>{formatDateTimeShort(key.created_at, timezone)}</span>
                      <small>{by}</small>
                    </div>
                  </td>
                  <td className="table-muted">{used}</td>
                  <td>{expires}</td>
                  <td className="table-action">
                    <button type="button" className="button-danger" onClick={revokeThis} disabled={busy}>
                      Revoke
                    </button>
                  </td>
                </tr>
              )
            })}
          </Table>
        )}
      </section>
    </>
  )
}
