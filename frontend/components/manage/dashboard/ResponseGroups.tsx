'use client'

import { useState } from 'react'
import { Chevron } from '@/components/icons'
import ResponseChart from '@/components/status/ResponseChart'
import { groupResponseTimes } from '@/app/manage/(panel)/services/actions'
import type { ResponseTimes } from '@/lib/types'

export interface ResponseGroup {
  key: string
  name: string
  services: { id: string; name: string }[]
  initial: ResponseTimes | null
}

function GroupChart({ group, timezone, open, onToggle }: { group: ResponseGroup; timezone: string; open: boolean; onToggle: () => void }) {
  const ids = group.services.map(function (service) {
    return service.id
  })

  function load(range: string, service: string) {
    let wanted = ids
    if (service) {
      wanted = [service]
    }
    return groupResponseTimes(wanted, range)
  }

  let headingClass = 'board-heading'
  if (open) {
    headingClass = 'board-heading open'
  }

  return (
    <section className="board-section">
      <div className={headingClass}>
        <button type="button" className="board-toggle" onClick={onToggle} aria-expanded={open}>
          <strong>{group.name}</strong>
          <span className="collapsible-count">{group.services.length}</span>
        </button>
        <span className="board-right">
          <button type="button" className="board-chevron" onClick={onToggle} aria-label={'Show or hide ' + group.name} tabIndex={-1}>
            <Chevron open={open} />
          </button>
        </span>
      </div>
      {open && (
        <div className="board-services">
          {group.initial && <ResponseChart initial={group.initial} services={group.services} timezone={timezone} loader={load} title={null} />}
          {!group.initial && <p className="manage-empty">No response times yet.</p>}
        </div>
      )}
    </section>
  )
}

export default function ResponseGroups({ groups, timezone }: { groups: ResponseGroup[]; timezone: string }) {
  const [open, setOpen] = useState<string[]>(function () {
    if (groups.length === 0) {
      return []
    }
    return [groups[0].key]
  })

  if (groups.length === 0) {
    return <p className="manage-empty">No services yet.</p>
  }

  return (
    <div className="live-service-list board-list">
      {groups.map(function (group) {
        const isOpen = open.includes(group.key)

        function toggle() {
          if (isOpen) {
            setOpen(
              open.filter(function (key) {
                return key !== group.key
              }),
            )
          } else {
            setOpen(open.concat([group.key]))
          }
        }

        return <GroupChart key={group.key} group={group} timezone={timezone} open={isOpen} onToggle={toggle} />
      })}
    </div>
  )
}
