'use client'

import Link from 'next/link'
import type { ReactNode } from 'react'
import { Settings } from '@/components/icons'

export default function IntegrationCard({
  id,
  icon,
  iconClass,
  name,
  description,
  configured,
  enabled,
  configureText,
  onToggle,
  onConfigure,
  href,
  busy,
}: {
  id: string
  icon: ReactNode
  iconClass: string
  name: string
  description: string
  configured: boolean
  enabled: boolean
  configureText: string
  onToggle?: (id: string, on: boolean) => void
  onConfigure?: () => void
  href?: string
  busy: boolean
}) {
  function change(event: React.ChangeEvent<HTMLInputElement>) {
    if (onToggle) {
      onToggle(id, event.target.checked)
    }
  }

  let action = null
  if (href) {
    action = (
      <Link href={href} className="integration-configure">
        <Settings /> {configureText}
      </Link>
    )
  } else {
    action = (
      <button type="button" className="integration-configure" onClick={onConfigure}>
        <Settings /> {configureText}
      </button>
    )
  }

  let switchTitle = 'Set it up first with ' + configureText
  if (configured) {
    switchTitle = 'Turn ' + name + ' on or off'
  }

  return (
    <article className="integration-card">
      <span className={'integration-icon ' + iconClass}>{icon}</span>
      <h3>{name}</h3>
      <p>{description}</p>
      <div className="integration-foot">
        {action}
        {onToggle && (
          <label className="switch" title={switchTitle}>
            <input type="checkbox" checked={configured && enabled} onChange={change} disabled={!configured || busy} aria-label={switchTitle} />
            <span className="switch-track" />
          </label>
        )}
        {!onToggle && configured && <span className="integration-status">Set up</span>}
        {!onToggle && !configured && <span className="integration-status off">Not set up</span>}
      </div>
    </article>
  )
}
