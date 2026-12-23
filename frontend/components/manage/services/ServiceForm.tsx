'use client'

import { useActionState, useState } from 'react'
import type { FormState } from '@/app/manage/actions'
import { createService, updateService } from '@/app/manage/(panel)/services/actions'
import { useResultToast } from '@/components/manage/toast/Toasts'
import DockerTarget from '@/components/manage/services/DockerTarget'
import ProtocolFields, { hasProtocolFields } from '@/components/manage/services/ProtocolFields'
import ServerFields from '@/components/manage/services/ServerFields'
import PasswordInput from '@/components/manage/PasswordInput'
import type { DockerHostsResponse } from '@/lib/docker'
import { CHANNEL_OPTIONS } from '@/lib/notifications'
import {
  checkTypeGroups,
  checkTypeInfo,
  DNS_RECORD_TYPES,
  HTTP_METHODS,
  INTERVAL_UNITS,
  splitInterval,
  type ManageGroup,
  type ManageService,
  type PageChoice,
} from '@/lib/services'
import { useFormSubmit, useKeepValuesSubmit } from '@/lib/use-form-submit'

const initialState: FormState = { error: null, success: null }
/** A real browser needs more time than the other checks. */
const BROWSER_TIMEOUT = '30'

const PUBLIC_FIGURES = [
  { value: 'cpu', label: 'CPU' },
  { value: 'memory', label: 'Memory' },
  { value: 'disk', label: 'Disk space, of the fullest disk' },
  { value: 'network', label: 'Network traffic' },
]

function startOnPage(service: ManageService | null): boolean {
  if (service) {
    return service.show_on_page
  }
  return true
}

export default function ServiceForm({
  groups,
  service,
  defaultGroupId,
  certificateText,
  dockerHosts,
  pages,
}: {
  groups: ManageGroup[]
  service: ManageService | null
  defaultGroupId: string
  certificateText: string | null
  dockerHosts: DockerHostsResponse | null
  /** The extra status pages. */
  pages: PageChoice[]
}) {
  let action = createService
  if (service) {
    action = updateService
  }
  const [state, formAction, pending] = useActionState(action, initialState)
  useResultToast(state)
  const { formRef, onSubmit: submitAndReset } = useFormSubmit(formAction, state)
  const submitAndKeep = useKeepValuesSubmit(formAction)
  let onSubmit = submitAndReset
  let resetRef: typeof formRef | null = formRef
  if (service) {
    onSubmit = submitAndKeep
    resetRef = null
  }

  let name = ''
  let url = ''
  let groupId = defaultGroupId
  let statuses = '200'
  let interval = 300
  let startType = 'http'
  let keyword = ''
  let keywordMode = 'present'
  let recordType = 'A'
  let dnsExpected = ''
  let certDays = '14'
  let slowAbove = ''
  let method = 'GET'
  let requestHeaders = ''
  let requestBody = ''
  let startAuth = 'none'
  let authUsername = ''
  let hasSecret = false
  let ignoreTls = false
  let maxRedirects = '10'
  let timeout = '10'
  let downAfter = ''
  let retryInterval = ''
  let upsideDown = false
  let jsonPath = ''
  let jsonExpected = ''
  let proxy = ''
  let clientCert = ''
  let hasClientKey = false
  if (service) {
    name = service.name
    url = service.url
    groupId = ''
    if (service.group_id) {
      groupId = service.group_id
    }
    statuses = service.expected_status.join(', ')
    interval = service.check_interval_seconds
    startType = service.check_type
    if (service.keyword) {
      keyword = service.keyword
    }
    if (service.keyword_absent) {
      keywordMode = 'absent'
    }
    if (service.dns_record_type) {
      recordType = service.dns_record_type
    }
    if (service.dns_expected) {
      dnsExpected = service.dns_expected
    }
    certDays = ''
    if (service.slow_above_ms !== null) {
      slowAbove = String(service.slow_above_ms)
    }
    if (service.cert_warn_days) {
      certDays = String(service.cert_warn_days)
    }
    method = service.http_method
    if (service.http_headers) {
      requestHeaders = service.http_headers
    }
    if (service.http_body) {
      requestBody = service.http_body
    }
    startAuth = service.auth_type
    if (service.auth_username) {
      authUsername = service.auth_username
    }
    hasSecret = service.has_auth_secret
    ignoreTls = service.ignore_tls
    maxRedirects = String(service.max_redirects)
    timeout = String(service.timeout_seconds)
    if (service.down_after_checks !== null) {
      downAfter = String(service.down_after_checks)
    }
    if (service.retry_interval_seconds !== null) {
      retryInterval = String(service.retry_interval_seconds)
    }
    upsideDown = service.upside_down
    if (service.json_path) {
      jsonPath = service.json_path
    }
    if (service.json_expected) {
      jsonExpected = service.json_expected
    }
    if (service.http_proxy) {
      proxy = service.http_proxy
    }
    if (service.client_cert) {
      clientCert = service.client_cert
    }
    hasClientKey = service.has_client_key
  }

  const [checkType, setCheckType] = useState(startType)
  const [onPage, setOnPage] = useState(startOnPage(service))
  const [authType, setAuthType] = useState(startAuth)

  function changeAuth(event: React.ChangeEvent<HTMLSelectElement>) {
    setAuthType(event.target.value)
  }

  let requestOpen = false
  if (method !== 'GET' || requestHeaders !== '' || requestBody !== '' || startAuth !== 'none' || ignoreTls || maxRedirects !== '10' || proxy !== '' || clientCert !== '') {
    requestOpen = true
  }
  let keyPlaceholder = '-----BEGIN PRIVATE KEY-----'
  if (hasClientKey) {
    keyPlaceholder = 'Saved, leave empty to keep it'
  }
  let downOpen = false
  if (timeout !== '10' || downAfter !== '' || retryInterval !== '' || upsideDown) {
    downOpen = true
  }
  let savedChannels: string[] | null = null
  let resendMinutes = ''
  if (service) {
    savedChannels = service.notify_channels
    if (service.resend_minutes !== null && service.resend_minutes > 0) {
      resendMinutes = String(service.resend_minutes)
    }
  }
  let startNotifyMode = 'all'
  if (savedChannels !== null) {
    startNotifyMode = 'some'
  }
  const [notifyMode, setNotifyMode] = useState(startNotifyMode)
  let description = ''
  let publicLink = ''
  let pageIds: number[] = []
  let showLabel = 'Show on status page'
  if (pages.length > 0) {
    showLabel = 'Show on the main status page'
  }
  if (service) {
    description = service.description || ''
    publicLink = service.public_link || ''
    pageIds = service.page_ids
  }
  let publicFigures: string[] = []
  if (service) {
    publicFigures = service.public_figures
  }
  const pageOpen = description !== '' || publicLink !== '' || !onPage || pageIds.length > 0 || publicFigures.length > 0
  let notifyOpen = false
  if (savedChannels !== null || resendMinutes !== '') {
    notifyOpen = true
  }

  function pickNotifyMode(event: React.ChangeEvent<HTMLInputElement>) {
    setNotifyMode(event.target.value)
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

  /** A new server starts hidden, since visitors rarely need to see one. */
  function changeType(event: React.ChangeEvent<HTMLSelectElement>) {
    const next = event.target.value
    if (!service && next === 'server') {
      setOnPage(false)
    } else if (!service && checkType === 'server') {
      setOnPage(true)
    }
    setCheckType(next)
  }

  function changeOnPage(event: React.ChangeEvent<HTMLInputElement>) {
    setOnPage(event.target.checked)
  }

  const intervalParts = splitInterval(interval)

  let buttonText = 'Add service'
  if (service) {
    buttonText = 'Save changes'
  }
  if (pending) {
    buttonText = 'Saving…'
  }

  const typeInfo = checkTypeInfo(checkType)
  let targetType = 'text'
  if (checkType === 'http' || checkType === 'browser') {
    targetType = 'url'
  }
  const isAlert = checkType === 'alert'
  const isPush = checkType === 'push' || isAlert
  const sendsRequest = checkType === 'http' || checkType === 'websocket'
  let intervalLabel = 'Check every'
  let intervalHint = 'Between 30 seconds and 24 hours.'
  if (isPush) {
    intervalLabel = 'Expect a heartbeat every'
    intervalHint = 'Down when none arrives within this time, plus a tenth for slack (at least 10 seconds).'
  }
  let targetValue = url
  let dockerHostId: number | null = null
  if (service && service.check_type === 'docker') {
    dockerHostId = service.docker_host_id
  }
  if (service && service.check_type !== checkType) {
    targetValue = ''
  }

  let sameType: ManageService | null = null
  if (service && service.check_type === checkType) {
    sameType = service
  }
  let timeoutValue = timeout
  if (checkType === 'browser' && !sameType) {
    timeoutValue = BROWSER_TIMEOUT
  }

  let certificateHint = 'Leave empty to turn it off. Only for https:// addresses, checked every few hours.'
  if (certificateText) {
    certificateHint = 'The certificate is valid until ' + certificateText + '. Leave empty to turn the warning off.'
  }

  const keywordFields = (
    <div className="form-row">
      <label>
        <span>Keyword (optional)</span>
        <input name="keyword" defaultValue={keyword} maxLength={200} placeholder="e.g. Welcome" />
        <small className="field-hint">Looked for in the page, ignoring upper and lower case.</small>
      </label>
      <label>
        <span>The keyword</span>
        <select name="keyword_mode" defaultValue={keywordMode}>
          <option value="present">Must be on the page</option>
          <option value="absent">Must not be on the page</option>
        </select>
        <small className="field-hint">For example, down when the page says “Error”.</small>
      </label>
    </div>
  )

  const intervalField = (
    <label>
      <span>{intervalLabel}</span>
      <div className="interval-field">
        <input
          name="interval_amount"
          type="number"
          min={1}
          step={1}
          required
          defaultValue={intervalParts.amount}
          aria-label="Interval amount"
        />
        <select name="interval_unit" defaultValue={intervalParts.unit} aria-label="Interval unit">
          {INTERVAL_UNITS.map(function (unit) {
            return (
              <option value={unit.value} key={unit.value}>
                {unit.label}
              </option>
            )
          })}
        </select>
      </div>
      <small className="field-hint">{intervalHint}</small>
    </label>
  )

  return (
    <form ref={resetRef} action={formAction} onSubmit={onSubmit} className="manage-form">
      {service && <input type="hidden" name="id" value={service.id} />}
      <div className="form-row">
        <label>
          <span>Name</span>
          <input name="name" defaultValue={name} required maxLength={100} placeholder="e.g. Website" />
        </label>
        <label>
          <span>Group</span>
          <select name="group_id" defaultValue={groupId}>
            <option value="">No group (shown under Other)</option>
            {groups.map(function (group) {
              return (
                <option value={group.id} key={group.id}>
                  {group.name}
                </option>
              )
            })}
          </select>
        </label>
      </div>
      <div className="form-row">
        <label>
          <span>Check type</span>
          <select name="check_type" value={checkType} onChange={changeType}>
            {checkTypeGroups().map(function (group) {
              return (
                <optgroup label={group.name} key={group.name}>
                  {group.types.map(function (type) {
                    return (
                      <option value={type.value} key={type.value}>
                        {type.label}
                      </option>
                    )
                  })}
                </optgroup>
              )
            })}
          </select>
        </label>
        {checkType === 'dns' && (
          <label>
            <span>Record type</span>
            <select name="dns_record_type" defaultValue={recordType}>
              {DNS_RECORD_TYPES.map(function (type) {
                return (
                  <option value={type} key={type}>
                    {type}
                  </option>
                )
              })}
            </select>
          </label>
        )}
        {checkType !== 'dns' && !isAlert && intervalField}
        {isAlert && <input type="hidden" name="interval_amount" value="1" />}
        {isAlert && <input type="hidden" name="interval_unit" value="hours" />}
      </div>
      {checkType === 'docker' && (
        <DockerTarget
          key={'docker-' + checkType}
          hosts={dockerHosts}
          hostId={dockerHostId}
          container={targetValue}
        />
      )}
      {isPush && (
        <p className="field-hint">
          {typeInfo.hint} The URL shows on this service&apos;s page after you save it.
        </p>
      )}
      {checkType !== 'docker' && !isPush && (
        <label>
          <span>{typeInfo.target}</span>
          <input
            key={'target-' + checkType}
            name="url"
            type={targetType}
            defaultValue={targetValue}
            required
            placeholder={typeInfo.placeholder}
          />
          <small className="field-hint">{typeInfo.hint}</small>
        </label>
      )}
      {checkType === 'http' && (
        <>
          <div className="form-row">
            <label>
              <span>Expected status codes</span>
              <input name="expected_status" defaultValue={statuses} required placeholder="200, 204" />
              <small className="field-hint">Separate with commas. Any other code counts as down.</small>
            </label>
            <label>
              <span>Warn before the certificate runs out</span>
              <div className="interval-field">
                <input
                  name="cert_warn_days"
                  type="number"
                  min={1}
                  max={90}
                  step={1}
                  defaultValue={certDays}
                  placeholder="Off"
                  aria-label="Days before the certificate runs out"
                />
                <span className="interval-suffix">days before</span>
              </div>
              <small className="field-hint">{certificateHint}</small>
            </label>
          </div>
          {keywordFields}
          <div className="form-row">
            <label>
              <span>JSON value (optional)</span>
              <input name="json_path" defaultValue={jsonPath} maxLength={200} spellCheck={false} placeholder="e.g. data.status" className="code-field" />
              <small className="field-hint">A path in a JSON answer, like status or checks[0].state.</small>
            </label>
            <label>
              <span>Must be</span>
              <input name="json_expected" defaultValue={jsonExpected} maxLength={500} spellCheck={false} placeholder="e.g. ok" />
              <small className="field-hint">Empty means the value only has to be there. Compare true, 3 or null as written.</small>
            </label>
          </div>
        </>
      )}
      {checkType === 'browser' && keywordFields}
      {checkType === 'server' && <ServerFields service={sameType} />}
      {hasProtocolFields(checkType) && <ProtocolFields key={'protocol-' + checkType} checkType={checkType} service={sameType} />}
      {checkType === 'dns' && (
        <div className="form-row">
          <label>
            <span>Expected value (optional)</span>
            <input name="dns_expected" defaultValue={dnsExpected} maxLength={255} placeholder="203.0.113.10" />
            <small className="field-hint">Down when no record has this value. Empty means any record is fine.</small>
          </label>
          {intervalField}
        </div>
      )}
      {sendsRequest && (
        <details className="form-more" open={requestOpen}>
          <summary>Request</summary>
          <div className="form-more-body">
            {checkType === 'http' && (
              <div className="form-row">
                <label>
                  <span>Method</span>
                  <select name="http_method" defaultValue={method}>
                    {HTTP_METHODS.map(function (item) {
                      return (
                        <option value={item} key={item}>
                          {item}
                        </option>
                      )
                    })}
                  </select>
                </label>
                <label>
                  <span>Follow redirects</span>
                  <input name="max_redirects" type="number" min={0} max={20} step={1} defaultValue={maxRedirects} required />
                  <small className="field-hint">At most this many. With 0 the redirect itself is the answer.</small>
                </label>
              </div>
            )}
            <label>
              <span>Headers (optional)</span>
              <textarea
                name="http_headers"
                defaultValue={requestHeaders}
                rows={3}
                maxLength={8000}
                spellCheck={false}
                placeholder={'Accept: application/json\nX-Api-Key: …'}
                className="code-input"
              />
              <small className="field-hint">One per line, as Name: value.</small>
            </label>
            {checkType === 'http' && (
              <label>
                <span>Body (optional)</span>
                <textarea
                  name="http_body"
                  defaultValue={requestBody}
                  rows={3}
                  maxLength={65536}
                  spellCheck={false}
                  placeholder={'{"ping": true}'}
                  className="code-input"
                />
                <small className="field-hint">For POST, PUT and PATCH. JSON is sent as JSON unless a Content-Type header says otherwise.</small>
              </label>
            )}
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
                  <input name="auth_username" defaultValue={authUsername} maxLength={200} autoComplete="off" required />
                </label>
              )}
            </div>
            {authType !== 'none' && (
              <label>
                <span>{secretLabel}</span>
                <PasswordInput name="auth_secret" autoComplete="new-password" placeholder={secretPlaceholder} optional />
                <small className="field-hint">Stored encrypted. It is never shown again.</small>
              </label>
            )}
            <label className="check-row hint-row">
              <input type="checkbox" name="ignore_tls" defaultChecked={ignoreTls} />
              <span>
                <strong>Ignore certificate errors</strong>
                <small>For self-signed certificates. The check still fails when nothing answers.</small>
              </span>
            </label>
            <label>
              <span>Proxy (optional)</span>
              <input name="http_proxy" defaultValue={proxy} maxLength={500} spellCheck={false} autoComplete="off" placeholder="http://proxy.local:3128 or socks5://proxy.local:1080" />
              <small className="field-hint">The check goes through this proxy. A username and password can go in the address.</small>
            </label>
            <label>
              <span>Client certificate (optional)</span>
              <textarea
                name="client_cert"
                defaultValue={clientCert}
                rows={3}
                maxLength={20000}
                spellCheck={false}
                placeholder="-----BEGIN CERTIFICATE-----"
                className="code-input"
              />
              <small className="field-hint">For servers that ask for one (mTLS). In PEM, the chain may follow the certificate.</small>
            </label>
            <label>
              <span>Private key of the certificate</span>
              <textarea
                name="client_key"
                rows={3}
                maxLength={20000}
                spellCheck={false}
                autoComplete="off"
                placeholder={keyPlaceholder}
                className="code-input"
              />
              <small className="field-hint">Stored encrypted. It is never shown again. Emptying the certificate removes the key too.</small>
            </label>
          </div>
        </details>
      )}
      {isAlert && <input type="hidden" name="timeout_seconds" value={timeout} />}
      {!isAlert && (
        <details className="form-more" open={downOpen}>
          <summary>When it counts as down</summary>
          <div className="form-more-body">
            {isPush && <input type="hidden" name="timeout_seconds" value={timeout} />}
            <div className="form-row">
              {!isPush && (
                <label>
                  <span>Timeout</span>
                  <div className="interval-field">
                    <input key={'timeout-' + timeoutValue} name="timeout_seconds" type="number" min={1} max={60} step={1} defaultValue={timeoutValue} required aria-label="Timeout in seconds" />
                    <span className="interval-suffix">seconds</span>
                  </div>
                  <small className="field-hint">A check that takes longer fails. Between 1 and 60.</small>
                </label>
              )}
              <label>
                <span>Down after</span>
                <div className="interval-field">
                  <input name="down_after_checks" type="number" min={1} max={10} step={1} defaultValue={downAfter} placeholder="Default" aria-label="Failed checks in a row" />
                  <span className="interval-suffix">failed checks</span>
                </div>
                <small className="field-hint">In a row. Empty uses Settings → Monitoring.</small>
              </label>
            </div>
            {!isPush && (
              <label>
                <span>Retry every</span>
                <div className="interval-field">
                  <input name="retry_interval_seconds" type="number" min={20} max={86400} step={1} defaultValue={retryInterval} placeholder="Same as Check every" aria-label="Retry interval in seconds" />
                  <span className="interval-suffix">seconds</span>
                </div>
                <small className="field-hint">After a failed check, check again this soon until it counts as down. So you hear sooner, without checking often all the time.</small>
              </label>
            )}
            {!isPush && checkType !== 'server' && (
              <label className="check-row hint-row">
                <input type="checkbox" name="upside_down" defaultChecked={upsideDown} />
                <span>
                  <strong>Upside down</strong>
                  <small>Down when it answers, up when it doesn&apos;t. For a port or page that must stay closed.</small>
                </span>
              </label>
            )}
          </div>
        </details>
      )}
      <label>
        <span>Slow above (ms)</span>
        <input name="slow_above_ms" type="number" min={10} max={60000} step={1} defaultValue={slowAbove} placeholder="Off" />
        <small className="field-hint">
          Optional. You get a warning and the status page shows Degraded performance when its checks take longer than this.
          Leave it empty for no slow warnings.
        </small>
      </label>
      <details className="form-more" open={pageOpen}>
        <summary>Status page</summary>
        <div className="form-more-body">
          <label className="check-row hint-row">
            <input type="checkbox" name="show_on_page" checked={onPage} onChange={changeOnPage} />
            <span>
              <strong>{showLabel}</strong>
              <small>When off, it is still checked and you still get notifications, but visitors and subscribers don’t see it.</small>
            </span>
          </label>
          {pages.length > 0 && (
            <fieldset className="radio-stack">
              <legend>Also on</legend>
              <input type="hidden" name="pages_form" value="1" />
              {pages.map(function (page) {
                return (
                  <label className="check-row" key={page.id}>
                    <input type="checkbox" name="page_ids" value={page.id} defaultChecked={pageIds.includes(page.id)} />
                    <span>{page.name}</span>
                  </label>
                )
              })}
            </fieldset>
          )}
          {checkType === 'server' && (
            <fieldset className="radio-stack">
              <legend>Figures for visitors</legend>
              {PUBLIC_FIGURES.map(function (figure) {
                return (
                  <label className="check-row" key={figure.value}>
                    <input type="checkbox" name="public_figures" value={figure.value} defaultChecked={publicFigures.includes(figure.value)} />
                    <span>{figure.label}</span>
                  </label>
                )
              })}
              <small className="field-hint">
                Visitors see the latest numbers instead of the response time. The name, system, sizes, graphs and warnings of the server stay in the panel.
              </small>
            </fieldset>
          )}
          <label>
            <span>Description</span>
            <textarea name="description" rows={2} maxLength={500} defaultValue={description} placeholder="Optional, like: Our main website and blog" />
            <small className="field-hint">Shown under the name on the status page.</small>
          </label>
          <label>
            <span>Link</span>
            <input name="public_link" type="url" maxLength={2000} defaultValue={publicLink} placeholder="Optional, like https://example.com" />
            <small className="field-hint">Makes the name on the status page a link. The address that is checked is never shown.</small>
          </label>
        </div>
      </details>
      <details className="form-more" open={notifyOpen}>
        <summary>Notifications</summary>
        <div className="form-more-body">
          <fieldset className="radio-stack">
            <legend>Send to</legend>
            <label className="check-row">
              <input type="radio" name="notify_mode" value="all" checked={notifyMode === 'all'} onChange={pickNotifyMode} />
              <span>Every channel that is on</span>
            </label>
            <label className="check-row">
              <input type="radio" name="notify_mode" value="some" checked={notifyMode === 'some'} onChange={pickNotifyMode} />
              <span>Only these channels</span>
            </label>
          </fieldset>
          {notifyMode === 'some' && (
            <div className="permission-grid">
              {CHANNEL_OPTIONS.map(function (option) {
                let picked = false
                if (savedChannels !== null && savedChannels.includes(option.id)) {
                  picked = true
                }
                return (
                  <label className="check-row" key={option.id}>
                    <input type="checkbox" name="notify_channels" value={option.id} defaultChecked={picked} />
                    <span>{option.label}</span>
                  </label>
                )
              })}
            </div>
          )}
          <small className="field-hint">Channels are set up under Settings → Notifications. Email goes to panel users who turned it on in their Profile. Incidents and maintenance go to the channels of the services they affect.</small>
          <label>
            <span>Resend every</span>
            <div className="interval-field">
              <input name="resend_minutes" type="number" min={1} max={1440} step={1} defaultValue={resendMinutes} placeholder="Never" aria-label="Resend every minutes" />
              <span className="interval-suffix">minutes</span>
            </div>
            <small className="field-hint">Repeats the down message while it stays down. In a group that notifies for the whole group, the group setting is used.</small>
          </label>
        </div>
      </details>
      <div className="form-actions">
        <button type="submit" className="button-primary" disabled={pending}>
          {buttonText}
        </button>
      </div>
    </form>
  )
}
