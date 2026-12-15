import type { ReactNode } from 'react'
import { Chevron } from '@/components/icons'

export default function BoardHeading({
  name,
  badges,
  lead,
  status,
  actions,
  handle,
  onGrab,
  open,
  onToggle,
}: {
  name: string
  badges: ReactNode
  lead: ReactNode
  status: ReactNode
  actions: ReactNode
  handle: ReactNode
  onGrab?: Record<string, unknown>
  open: boolean
  onToggle: () => void
}) {
  let className = 'board-heading'
  if (open) {
    className = 'board-heading open'
  }
  if (onGrab) {
    className = className + ' can-grab'
  }
  return (
    <div className={className} {...onGrab}>
      {lead}
      <button type="button" className="board-toggle" onClick={onToggle} aria-expanded={open}>
        <strong>{name}</strong>
        {badges}
      </button>
      <span className="board-right">
        {status}
        {actions}
        {handle}
        <button type="button" className="board-chevron" onClick={onToggle} aria-label={'Show or hide ' + name} tabIndex={-1}>
          <Chevron open={open} />
        </button>
      </span>
    </div>
  )
}
