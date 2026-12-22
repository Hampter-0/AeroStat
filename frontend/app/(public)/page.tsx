import ArrowLink from '@/components/ArrowLink'
import RetryButton from '@/components/status/RetryButton'
import LastChecked from '@/components/status/LastChecked'
import Notice from '@/components/status/Notice'
import PastIncidents, { PAST_DAYS } from '@/components/status/PastIncidents'
import ResponseChart from '@/components/status/ResponseChart'
import ServiceSection from '@/components/status/ServiceSection'
import { AlertSmall, Check, Server, Tool } from '@/components/icons'
import { getIncidents, getIncidentsBetween, getResponseTimes, getStatus, getAllMaintenance, getUptime } from '@/lib/api'
import { getSiteConfig } from '@/lib/branding'
import { getDisplayTime } from '@/lib/visitor-time'
import { currentTimeMs, formatDateTimeShort, formatWindow, zoneAbbreviation } from '@/lib/time'
import { formatStatus } from '@/lib/format'
import type { Incident, MaintenanceWindow, ResponseTimes, ServiceStatus, UptimeStats } from '@/lib/types'
import { affectedLabels } from '@/lib/affected'
import { incidentTone } from '@/lib/incidents'

/** How many planned maintenance windows show before the link to the rest. */
const PLANNED_SHOWN = 3

export default async function Home() {
  const { timezone, siteTimezone } = await getDisplayTime()
  const { hiddenNotices } = await getSiteConfig()
  function showNotice(kind: string): boolean {
    return !hiddenNotices.includes(kind)
  }
  let dayNote = ''
  if (timezone !== siteTimezone) {
    dayNote = ' (' + zoneAbbreviation(siteTimezone) + ')'
  }
  let services: ServiceStatus[] = []
  let maintenanceWindows: MaintenanceWindow[] = []
  let incidents: Incident[] = []
  let uptimeResults: UptimeStats[] = []
  let pastIncidents: Incident[] = []
  let responseTimes: ResponseTimes | null = null
  let backendIsDown = false
  const renderedAt = currentTimeMs()

  try {
    const pastFrom = new Date(renderedAt - (PAST_DAYS + 1) * 24 * 60 * 60 * 1000).toISOString()
    const pastTo = new Date(renderedAt + 60 * 1000).toISOString()
    const loaded = await Promise.all([getStatus(), getAllMaintenance(), getIncidents(), getIncidentsBetween(pastFrom, pastTo), getResponseTimes('day', '')])
    services = loaded[0]
    maintenanceWindows = loaded[1]
    incidents = loaded[2]
    pastIncidents = loaded[3]
    responseTimes = loaded[4]
    uptimeResults = await Promise.all(
      services.map(function (service) {
        return getUptime(service.id)
      })
    )
  } catch {
    backendIsDown = true
  }

  if (backendIsDown) {
    return (
      <section className="status-unavailable">
        <h2>Status temporarily unavailable</h2>
        <p>We can&apos;t check the current status of our services right now. Please check back in a moment.</p>
        <RetryButton />
      </section>
    )
  }

  const uptimeByServiceId = new Map<string, UptimeStats>()
  let i = 0
  while (i < services.length) {
    uptimeByServiceId.set(services[i].id, uptimeResults[i])
    i = i + 1
  }

  const groups = new Map<string, ServiceStatus[]>()
  for (const service of services) {
    let groupName = service.group_name
    if (!groupName) {
      groupName = 'Other'
    }
    if (!groups.has(groupName)) {
      groups.set(groupName, [])
    }
    groups.get(groupName)!.push(service)
  }

  const maintenanceServiceIds: string[] = []
  for (const maintenanceWindow of maintenanceWindows) {
    if (maintenanceWindow.status === 'in_progress') {
      for (const serviceId of maintenanceWindow.affected_services || []) {
        maintenanceServiceIds.push(serviceId)
      }
    }
  }

  let allOnline = true
  let downCount = 0
  let anySlow = false
  let downInMaintenance = false
  let lastCheckedAt: string | null = null
  for (const service of services) {
    if (service.status === 'offline') {
      if (maintenanceServiceIds.includes(service.id)) {
        downInMaintenance = true
      } else {
        allOnline = false
        downCount = downCount + 1
      }
    }
    if (service.status === 'online' && typeof service.slow_ms === 'number') {
      anySlow = true
    }
    if (service.checked_at && (lastCheckedAt === null || service.checked_at > lastCheckedAt)) {
      lastCheckedAt = service.checked_at
    }
  }

  const ongoingIncidents: Incident[] = []
  for (const incident of incidents) {
    if (incident.status !== 'resolved') {
      ongoingIncidents.push(incident)
    }
  }

  const ongoingMaintenanceWindows: MaintenanceWindow[] = []
  for (const maintenanceWindow of maintenanceWindows) {
    if (maintenanceWindow.status === 'in_progress') {
      ongoingMaintenanceWindows.push(maintenanceWindow)
    }
  }

  let heroCheckClassName = 'operational-check'
  let heroText = 'Operational'
  let heroIcon = <Check size={34} />
  if (downInMaintenance || ongoingMaintenanceWindows.length > 0) {
    heroCheckClassName = 'operational-check maintenance'
    heroText = 'Maintenance'
    heroIcon = <Tool size={30} />
  }
  if (anySlow) {
    heroCheckClassName = 'operational-check degraded'
    heroText = 'Degraded performance'
    heroIcon = <AlertSmall size={34} />
  }
  if (ongoingIncidents.length > 0) {
    heroCheckClassName = 'operational-check degraded'
    heroText = 'Degraded'
    heroIcon = <AlertSmall size={34} />
  }
  if (!allOnline) {
    heroCheckClassName = 'operational-check down'
    heroText = 'Partial outage'
    heroIcon = <AlertSmall size={34} />
    if (downCount === services.length) {
      heroText = 'Major outage'
    }
  }
  if (services.length === 0) {
    heroCheckClassName = 'operational-check empty'
    heroText = 'No services yet'
    heroIcon = <Server size={30} />
  }

  const explainedServiceIds = new Set<string>()
  for (const incident of ongoingIncidents) {
    for (const serviceId of incident.affected_services || []) {
      explainedServiceIds.add(serviceId)
    }
  }
  for (const maintenanceWindow of ongoingMaintenanceWindows) {
    for (const serviceId of maintenanceWindow.affected_services || []) {
      explainedServiceIds.add(serviceId)
    }
  }

  const unexplainedDownNames: string[] = []
  for (const service of services) {
    if (service.status === 'offline' && !explainedServiceIds.has(service.id)) {
      unexplainedDownNames.push(service.name)
    }
  }

  let downNoticeText = ''
  if (unexplainedDownNames.length === 1) {
    downNoticeText = unexplainedDownNames[0] + ' is not responding'
  } else if (unexplainedDownNames.length > 1) {
    downNoticeText = unexplainedDownNames.join(', ') + ' are not responding'
  }

  const slowServices = services.filter(function (service) {
    return typeof service.slow_ms === 'number' && service.status === 'online'
  })
  let slowNoticeText = ''
  let slowNoticeHref = ''
  if (slowServices.length > 0) {
    slowNoticeHref = '#service-' + encodeURIComponent(slowServices[0].id)
  }
  if (slowServices.length === 1) {
    slowNoticeText = slowServices[0].name + ' responds slowly, ' + slowServices[0].slow_ms + ' ms'
    if (typeof slowServices[0].slow_limit_ms === 'number') {
      slowNoticeText = slowNoticeText + ' (limit ' + slowServices[0].slow_limit_ms + ' ms)'
    }
  } else if (slowServices.length > 1) {
    const labels = affectedLabels(
      slowServices.map(function (service) {
        return service.id
      }),
      services
    )
    if (labels.length === 1 && labels[0] === 'All') {
      slowNoticeText = 'All services respond slowly'
    } else {
      let names = labels.join(', ')
      if (labels.length > 1) {
        names = labels.slice(0, -1).join(', ') + ' and ' + labels[labels.length - 1]
      }
      slowNoticeText = names + ' respond slowly'
    }
  }

  const staleServices = services.filter(function (service) {
    return service.stale
  })
  let staleNoticeText = ''
  if (staleServices.length > 0 && staleServices.length === services.length) {
    staleNoticeText = 'Checks have not run for a while, so the status below may be out of date'
  } else if (staleServices.length === 1) {
    staleNoticeText = staleServices[0].name + ' has not been checked for a while, so its status may be out of date'
  } else if (staleServices.length > 1) {
    staleNoticeText = staleServices.length + ' services have not been checked for a while, so their status may be out of date'
  }

  const plannedWindows = maintenanceWindows
    .filter(function (maintenanceWindow) {
      return maintenanceWindow.status === 'scheduled'
    })
    .sort(function (a, b) {
      return new Date(a.scheduled_start).getTime() - new Date(b.scheduled_start).getTime()
    })
  const morePlanned = plannedWindows.length - PLANNED_SHOWN

  const groupEntries = Array.from(groups.entries())

  return (
    <>
      <section className="operational-hero">
        <span className={heroCheckClassName}>
          {heroIcon}
        </span>
        <h1>{heroText}</h1>
        {lastCheckedAt && <LastChecked checkedAt={lastCheckedAt} renderedAt={renderedAt} />}
        <ArrowLink href="/incidents">Incident history</ArrowLink>
      </section>

      {showNotice('down') && downNoticeText && <Notice tone="red" kind="alert" title="Service disruption" text={downNoticeText} />}

      {showNotice('slow') && slowNoticeText && <Notice tone="amber" kind="alert" title="Degraded performance" text={slowNoticeText} href={slowNoticeHref} />}

      {showNotice('stale') && staleNoticeText && <Notice tone="amber" kind="clock" title="Late checks" text={staleNoticeText} />}

      {showNotice('incidents') && ongoingIncidents.map(function (incident) {
        return (
          <Notice
            tone={incidentTone(incident.status, incident.severity)}
            kind="alert"
            title={incident.title}
            text={'Ongoing incident, ' + formatStatus(incident.status).toLowerCase()}
            href={'/incidents/' + incident.id}
            key={'incident-' + incident.id}
          />
        )
      })}

      {showNotice('maintenance_now') && ongoingMaintenanceWindows.map(function (maintenanceWindow) {
        return (
          <Notice
            tone="blue"
            kind="wrench"
            title={maintenanceWindow.title}
            text={'Maintenance in progress, until ' + formatDateTimeShort(maintenanceWindow.scheduled_end, timezone)}
            href={'/maintenance/' + maintenanceWindow.id}
            key={'ongoing-maintenance-' + maintenanceWindow.id}
          />
        )
      })}

      {showNotice('maintenance_planned') && plannedWindows.slice(0, PLANNED_SHOWN).map(function (maintenanceWindow) {
        return (
          <Notice
            tone="amber"
            kind="clock"
            title={maintenanceWindow.title}
            text={'Scheduled maintenance, ' + formatWindow(maintenanceWindow.scheduled_start, maintenanceWindow.scheduled_end, timezone)}
            href={'/maintenance/' + maintenanceWindow.id}
            key={'planned-maintenance-' + maintenanceWindow.id}
          />
        )
      })}

      {showNotice('maintenance_planned') && morePlanned > 0 && (
        <p className="notice-more">
          <ArrowLink href="/maintenance">{morePlanned} more planned maintenance</ArrowLink>
        </p>
      )}

      <section className="live-status">
        <div className="live-status-head">
          <h2>Live Status</h2>
          {services.length > 0 && (
            <p>
              Uptime over the past 60 days. <ArrowLink href="/uptime">View historical uptime</ArrowLink>
            </p>
          )}
        </div>
        {services.length === 0 && (
          <p className="live-status-empty">Nothing is being monitored yet. Services show up here as soon as they are added.</p>
        )}
        <div className="live-service-list">
          {groupEntries.map(function (entry, index) {
            const groupName = entry[0]
            const groupServices = entry[1]
            let open = false
            const groupOpen = groupServices[0].group_open
            if (groupOpen === null) {
              open = index === 0
            } else {
              open = groupOpen
            }

            return (
              <ServiceSection
                groupName={groupName}
                services={groupServices}
                uptimeByServiceId={uptimeByServiceId}
                maintenanceServiceIds={maintenanceServiceIds}
                defaultOpen={open}
                dayNote={dayNote}
                renderedAt={renderedAt}
                key={groupName}
              />
            )
          })}
        </div>
      </section>

      {responseTimes && services.length > 0 && (
        <ResponseChart
          initial={responseTimes}
          services={services.map(function (service) {
            return { id: service.id, name: service.name }
          })}
          timezone={timezone}
        />
      )}

      <PastIncidents incidents={pastIncidents} timezone={timezone} now={renderedAt} />
    </>
  )
}