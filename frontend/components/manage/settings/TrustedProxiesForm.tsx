'use client'

import { useRef } from 'react'
import SettingsForm from '@/components/manage/settings/SettingsForm'

const CLOUDFLARE = [
  '173.245.48.0/20',
  '103.21.244.0/22',
  '103.22.200.0/22',
  '103.31.4.0/22',
  '141.101.64.0/18',
  '108.162.192.0/18',
  '190.93.240.0/20',
  '188.114.96.0/20',
  '197.234.240.0/22',
  '198.41.128.0/17',
  '162.158.0.0/15',
  '104.16.0.0/13',
  '104.24.0.0/14',
  '172.64.0.0/13',
  '131.0.72.0/22',
  '2400:cb00::/32',
  '2606:4700::/32',
  '2803:f800::/32',
  '2405:b500::/32',
  '2405:8100::/32',
  '2a06:98c0::/29',
  '2c0f:f248::/32',
]

export default function TrustedProxiesForm({
  saved,
  seenIp,
  isAdmin,
}: {
  saved: string
  seenIp: string | null
  isAdmin: boolean
}) {
  const fieldRef = useRef<HTMLTextAreaElement>(null)

  function addCloudflare() {
    const field = fieldRef.current
    if (!field) {
      return
    }
    const current = field.value
      .split(/[\s,]+/)
      .map(function (entry) {
        return entry.trim()
      })
      .filter(function (entry) {
        return entry !== ''
      })
    const missing = CLOUDFLARE.filter(function (range) {
      return !current.includes(range)
    })
    field.value = current.concat(missing).join('\n')
    field.dispatchEvent(new Event('input', { bubbles: true }))
    field.focus()
  }

  let seenText = 'Unknown'
  if (seenIp) {
    seenText = seenIp
  }

  return (
    <SettingsForm>
      <label>
        <span>Trusted proxies</span>
        <textarea
          ref={fieldRef}
          key={'trusted_proxies-' + saved}
          name="trusted_proxies"
          defaultValue={saved}
          rows={5}
          placeholder={'One IP address or range per line, like\n203.0.113.10\n10.0.0.0/8'}
          disabled={!isAdmin}
          spellCheck={false}
        />
        <small className="field-hint">
          AeroStatus only believes the visitor address in X-Forwarded-For when it comes through one of these. Leave empty to trust your own reverse
          proxy on this server, like before. Sign-in limits and the activity log use this address.
          {!isAdmin && ' Only an admin can change it.'}
        </small>
      </label>
      <p className="trusted-proxies-ip">
        Your IP as AeroStatus sees it: <strong>{seenText}</strong>
      </p>
      {isAdmin && (
        <div className="trusted-proxies-actions">
          <button type="button" className="button-secondary" onClick={addCloudflare}>
            Add Cloudflare ranges
          </button>
        </div>
      )}
    </SettingsForm>
  )
}
