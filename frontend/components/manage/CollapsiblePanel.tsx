'use client'

import { useState, type ReactNode } from 'react'
import { Chevron } from '@/components/icons'
import { useStoredList } from '@/lib/use-stored-list'

const LIMIT = 10

export default function CollapsiblePanel({
  id,
  title,
  items,
  empty,
}: {
  id: string
  title: string
  items: ReactNode[]
  empty: string
}) {
  const [closed, setClosed] = useStoredList('aerostatus-closed-panels')
  const [showAll, setShowAll] = useState(false)
  const open = !closed.includes(id)

  function toggle() {
    if (open) {
      setClosed(closed.concat([id]))
    } else {
      setClosed(
        closed.filter(function (item) {
          return item !== id
        }),
      )
    }
  }

  function more() {
    setShowAll(true)
  }

  let shown = items
  if (!showAll && items.length > LIMIT + 2) {
    shown = items.slice(0, LIMIT)
  }
  const hidden = items.length - shown.length

  let headingClass = 'board-heading'
  if (open) {
    headingClass = 'board-heading open'
  }

  return (
    <section className="board-section">
      <div className={headingClass}>
        <button type="button" className="board-toggle" onClick={toggle} aria-expanded={open}>
          <strong>{title}</strong>
          <span className="collapsible-count">{items.length}</span>
        </button>
        <span className="board-right">
          <button type="button" className="board-chevron" onClick={toggle} aria-label={'Show or hide ' + title} tabIndex={-1}>
            <Chevron open={open} />
          </button>
        </span>
      </div>
      {open && (
        <div className="board-services">
          {items.length === 0 && <p className="manage-empty">{empty}</p>}
          {items.length > 0 && <div className="manage-list">{shown}</div>}
          {hidden > 0 && (
            <button type="button" className="link-button collapsible-more" onClick={more}>
              Show {hidden} more
            </button>
          )}
        </div>
      )}
    </section>
  )
}
