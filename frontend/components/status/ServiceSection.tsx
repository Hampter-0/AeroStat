'use client'

import { useEffect, useState } from 'react'
import type { DayHistory, ServiceStatus, UptimeStats } from '@/lib/types'
import { Chevron } from '@/components/icons'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'
import ServiceCard from './ServiceCard'

export default function ServiceSection({
  groupName,
  services,
  uptimeByServiceId,
  maintenanceServiceIds,
  defaultOpen,
  dayNote,
  renderedAt,
}: {
  groupName: string
  services: ServiceStatus[]
  uptimeByServiceId: Map<string, UptimeStats>
  maintenanceServiceIds: string[]
  defaultOpen: boolean
  dayNote: string
  renderedAt: number
}) {
  const [open, setOpen] = useState(defaultOpen)

  useEffect(
    function () {
      function showTarget() {
        const id = decodeURIComponent(window.location.hash.replace('#service-', ''))
        const found = services.some(function (service) {
          return service.id === id
        })
        if (!found) {
          return
        }
        setOpen(true)
        window.requestAnimationFrame(function () {
          const card = document.getElementById('service-' + id)
          if (card) {
            card.scrollIntoView({ behavior: 'smooth', block: 'center' })
          }
        })
      }
      showTarget()
      window.addEventListener('hashchange', showTarget)
      return function () {
        window.removeEventListener('hashchange', showTarget)
      }
    },
    [services]
  )

  let allOnline = true
  let downCount = 0
  let inMaintenance = false
  let anySlow = false
  for (const service of services) {
    if (service.status === 'online' && typeof service.slow_ms === 'number') {
      anySlow = true
    }
    if (service.status === 'offline') {
      if (maintenanceServiceIds.includes(service.id)) {
        inMaintenance = true
      } else {
        allOnline = false
        downCount = downCount + 1
      }
    }
  }

  let statusClassName = 'live-section-status'
  let statusText = 'Operational'
  let dotClassName = 'live-check'
  let statusKind: GlyphKind = 'check'
  if (anySlow) {
    statusClassName = 'live-section-status slow'
    statusText = 'Degraded performance'
    dotClassName = 'live-check slow'
    statusKind = 'alert'
  }
  if (inMaintenance) {
    statusClassName = 'live-section-status maintenance'
    statusText = 'Maintenance'
    dotClassName = 'live-check maintenance'
    statusKind = 'wrench'
  }
  if (!allOnline) {
    statusClassName = 'live-section-status down'
    statusText = 'Partial outage'
    if (downCount === services.length) {
      statusText = 'Outage'
    }
    dotClassName = 'live-check down'
    statusKind = 'alert'
  }

  function toggleOpen() {
    setOpen(!open)
  }

  return (
    <section className="live-service-section">
      <button className="live-section-heading" onClick={toggleOpen} aria-expanded={open}>
        <strong>{groupName}</strong>
        <span className="live-section-right">
          <span className={statusClassName}>
            <span className={dotClassName}>
              <StatusGlyph kind={statusKind} size={20} />
            </span>
            {statusText}
          </span>
          <Chevron open={open} />
        </span>
      </button>
      {open && (
        <div className="live-section-services">
          {services.map(function (service) {
            let uptimePercent = null
            let days: DayHistory[] = []
            if (uptimeByServiceId.has(service.id)) {
              const uptime = uptimeByServiceId.get(service.id)!
              if (uptime.total_checks > 0) {
                uptimePercent = uptime.uptime_percent
              }
              days = uptime.days
            }

            return (
              <ServiceCard
                service={service}
                uptimePercent={uptimePercent}
                inMaintenance={maintenanceServiceIds.includes(service.id)}
                days={days}
                dayNote={dayNote}
                renderedAt={renderedAt}
                key={service.id}
              />
            )
          })}
        </div>
      )}
    </section>
  )
}