'use client'

import { useState } from 'react'
import PasswordInput from '@/components/manage/PasswordInput'
import type { ManageService } from '@/lib/services'

const TLS_TYPES = ['mqtt', 'kafka', 'grpc', 'mongodb']
const TYPES = [...TLS_TYPES, 'snmp', 'radius', 'steam']

export function hasProtocolFields(checkType: string): boolean {
  return TYPES.includes(checkType)
}

function SecretField({ label, hint, placeholder, saved }: { label: string; hint: string; placeholder: string; saved: boolean }) {
  let shown = placeholder
  if (saved) {
    shown = 'Saved, leave empty to keep it'
  }
  return (
    <label>
      <span>{label}</span>
      <PasswordInput name="auth_secret" autoComplete="new-password" placeholder={shown} optional />
      <small className="field-hint">{hint} Stored encrypted. It is never shown again.</small>
    </label>
  )
}

/** The options of brokers, databases, network devices and gRPC services. `service` is null when it had another type. */
export default function ProtocolFields({ checkType, service }: { checkType: string; service: ManageService | null }) {
  let query = ''
  let expected = ''
  let keyword = ''
  let username = ''
  let hasSecret = false
  let startTls = false
  let ignoreTls = false
  if (service) {
    query = service.probe_query || ''
    expected = service.json_expected || ''
    keyword = service.keyword || ''
    username = service.auth_username || ''
    hasSecret = service.has_auth_secret
    startTls = service.use_tls
    ignoreTls = service.ignore_tls
  }
  const [useTls, setUseTls] = useState(startTls)

  function changeTls(event: React.ChangeEvent<HTMLInputElement>) {
    setUseTls(event.target.checked)
  }

  return (
    <>
      {checkType === 'snmp' && (
        <>
          <SecretField label="Community (optional)" placeholder="public" saved={hasSecret} hint="Empty uses “public”." />
          <div className="form-row">
            <label>
              <span>OID (optional)</span>
              <input name="probe_query" defaultValue={query} maxLength={200} spellCheck={false} placeholder="1.3.6.1.2.1.1.3.0" className="code-field" />
              <small className="field-hint">The value to ask for. Empty asks how long the device has been running.</small>
            </label>
            <label>
              <span>Must be (optional)</span>
              <input name="json_expected" defaultValue={expected} maxLength={500} spellCheck={false} placeholder="e.g. 1" />
              <small className="field-hint">Down when the value is something else. Empty means any value is fine.</small>
            </label>
          </div>
        </>
      )}
      {checkType === 'radius' && (
        <div className="form-row">
          <SecretField label="Shared secret" placeholder="The secret" saved={hasSecret} hint="The server must know AeroStatus’s address as a client with this secret." />
          <label>
            <span>Username (optional)</span>
            <input name="auth_username" defaultValue={username} maxLength={200} autoComplete="off" />
            <small className="field-hint">
              Empty asks for the server’s status. Fill in a name when the server doesn’t answer that. It then gets a sign-in with a wrong password, and refusing it counts as up.
            </small>
          </label>
        </div>
      )}
      {checkType === 'steam' && (
        <SecretField label="Steam Web API key" placeholder="The key" saved={hasSecret} hint="Make one at steamcommunity.com/dev/apikey." />
      )}
      {checkType === 'mqtt' && (
        <>
          <div className="form-row">
            <label>
              <span>Username (optional)</span>
              <input name="auth_username" defaultValue={username} maxLength={200} autoComplete="off" />
              <small className="field-hint">With a username, the sign-in has to work too.</small>
            </label>
            <SecretField label="Password (optional)" placeholder="The password" saved={hasSecret} hint="" />
          </div>
          <div className="form-row">
            <label>
              <span>Topic (optional)</span>
              <input name="probe_query" defaultValue={query} maxLength={200} spellCheck={false} placeholder="e.g. sensors/door" className="code-field" />
              <small className="field-hint">Down when no message arrives on it within the timeout. A retained message arrives right away.</small>
            </label>
            <label>
              <span>Message must contain (optional)</span>
              <input name="keyword" defaultValue={keyword} maxLength={200} placeholder="e.g. online" />
              <small className="field-hint">Only with a topic. The first message counts, upper and lower case don’t matter.</small>
            </label>
          </div>
        </>
      )}
      {checkType === 'grpc' && (
        <label>
          <span>Service name (optional)</span>
          <input name="probe_query" defaultValue={query} maxLength={200} spellCheck={false} placeholder="e.g. shop.Orders" className="code-field" />
          <small className="field-hint">Asked from the standard health service. Empty asks about the whole server.</small>
        </label>
      )}
      {TLS_TYPES.includes(checkType) && (
        <label className="check-row hint-row">
          <input type="checkbox" name="use_tls" checked={useTls} onChange={changeTls} />
          <span>
            <strong>Use TLS</strong>
            <small>For a port that only takes encrypted connections. The certificate must be valid.</small>
          </span>
        </label>
      )}
      {TLS_TYPES.includes(checkType) && useTls && (
        <label className="check-row hint-row">
          <input type="checkbox" name="ignore_tls" defaultChecked={ignoreTls} />
          <span>
            <strong>Ignore certificate errors</strong>
            <small>For self-signed certificates. The check still fails when nothing answers.</small>
          </span>
        </label>
      )}
    </>
  )
}
