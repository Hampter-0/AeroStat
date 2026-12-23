import Link from 'next/link'
import ArrowLink from '@/components/ArrowLink'
import LiveRefresh from '@/components/LiveRefresh'
import { AlertSmall, AlertTriangle, Arrow, Check, ExternalLink, Server, Tool } from '@/components/icons'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'
import ActivityList from '@/components/manage/ActivityList'
import CopyButton from '@/components/manage/CopyButton'
import DismissBackupWarning from '@/components/manage/dashboard/DismissBackupWarning'
import DismissNotice from '@/components/manage/dashboard/DismissNotice'
import { readDismissed } from '@/lib/dismissed'
import { when } from '@/lib/when'
import ResponseGroups, { type ResponseGroup } from '@/components/manage/dashboard/ResponseGroups'
import type { ActivityResponse } from '@/lib/activity'
import type { ManageService, ManageServicesResponse } from '@/lib/services'
import { UPDATE_COMMAND, getVersionInfo } from '@/lib/version'
import { affectedLabels } from '@/lib/affected'
import { getPanelIncident, getPanelIncidents, getPanelMaintenance } from '@/lib/panel-api'
import { getSiteConfig } from '@/lib/branding'
import { formatStatus } from '@/lib/format'
import { incidentTone } from '@/lib/incidents'
import { can, manageFetch, requireUser, getPanelStatus } from '@/lib/manage'
import { currentTimeMs, formatDateTimeShort, formatDuration } from '@/lib/time'
import type { IncidentDetail, MaintenanceWindow, ResponseTimes, ServiceStatus } from '@/lib/types'
import PageHeader from '@/components/manage/PageHeader'
import StateBadge from '@/components/StateBadge'
import { IncidentIcon, MaintenanceIcon } from '@/components/status/EventMarker'

interface DashboardData {
  response_times: { service_id: string; points: { hour: string; avg_ms: number | null }[] }[]
  stats: { days: number; incidents: number; mean_minutes_to_resolve: number | null; downtime_minutes: number }
  backup_failure?: { at: string; description: string; error: string } | null
  still_down?: { service_id: string; incident_id: number; title: string }[]
}

const UPCOMING_DAYS = 7
const RECENT_ACTIVITY = 8

function minutesText(minutes: number | null): string {
  if (minutes === null) {
    return '–'
  }
  if (minutes === 0) {
    return '0m'
  }
  return formatDuration(minutes * 60000)
}

export default async function ManageOverviewPage() {
  const user = await requireUser()
  const { timezone } = await getSiteConfig()
  const canIncidents = can(user, 'incidents.view')
  const canMaintenance = can(user, 'maintenance.view')
  const canServices = can(user, 'services.view')

  const [panelServices, dashboard, version, activity, incidents, maintenance, manageServices, dismissed] = await Promise.all([
    when(canServices, getPanelStatus),
    manageFetch<DashboardData>('/dashboard'),
    getVersionInfo(),
    when(can(user, 'activity.view'), function () {
      return manageFetch<ActivityResponse>('/activity?per_page=' + RECENT_ACTIVITY)
    }),
    when(canIncidents, getPanelIncidents),
    when(canMaintenance, getPanelMaintenance),
    when(canServices, function () {
      return manageFetch<ManageServicesResponse>('/services')
    }),
    readDismissed(),
  ])
  const services = panelServices || []
  const now = currentTimeMs()

  const ongoingIds = (incidents || [])
    .filter(function (incident) {
      return incident.status !== 'resolved'
    })
    .map(function (incident) {
      return String(incident.id)
    })
  const ongoing: IncidentDetail[] = []
  for (const detail of await Promise.all(ongoingIds.map(getPanelIncident))) {
    if (detail) {
      ongoing.push(detail)
    }
  }

  const inProgress: MaintenanceWindow[] = []
  const upcoming: MaintenanceWindow[] = []
  if (maintenance) {
    for (const item of maintenance) {
      if (item.status === 'in_progress') {
        inProgress.push(item)
      } else if (item.status === 'scheduled' && new Date(item.scheduled_start).getTime() - now < UPCOMING_DAYS * 86400000) {
        upcoming.push(item)
      }
    }
    upcoming.reverse()
  }

  const down: ServiceStatus[] = []
  for (const service of services) {
    if (service.status === 'offline') {
      down.push(service)
    }
  }

  const explained = new Set<string>()
  for (const incident of ongoing) {
    for (const serviceId of incident.affected_services || []) {
      explained.add(serviceId)
    }
  }
  for (const item of inProgress) {
    for (const serviceId of item.affected_services || []) {
      explained.add(serviceId)
    }
  }
  const unexplained: ServiceStatus[] = []
  for (const service of down) {
    if (!explained.has(service.id)) {
      unexplained.push(service)
    }
  }

  const stillDown = new Map<string, { incident_id: number; title: string }>()
  for (const item of dashboard.still_down || []) {
    stillDown.set(item.service_id, item)
  }
  const downHintParts: string[] = []
  if (
    unexplained.some(function (service) {
      return !stillDown.has(service.id)
    })
  ) {
    downHintParts.push('Visitors see these services as down, but no incident or maintenance explains why.')
  }
  if (
    unexplained.some(function (service) {
      return stillDown.has(service.id)
    })
  ) {
    downHintParts.push('A service that never came back after its incident was resolved is listed here too. Reopen the incident if the problem isn’t over.')
  }

  const serviceUrls = new Map<string, string>()
  const expiring: ManageService[] = []
  if (manageServices) {
    for (const service of manageServices.services) {
      serviceUrls.set(service.id, service.url)
      if (service.cert_expires_at && service.cert_warn_days) {
        const left = new Date(service.cert_expires_at).getTime() - now
        if (left < service.cert_warn_days * 86400000) {
          expiring.push(service)
        }
      }
    }
    expiring.sort(function (a, b) {
      return new Date(a.cert_expires_at || 0).getTime() - new Date(b.cert_expires_at || 0).getTime()
    })
  }

  let updateKey = ''
  if (version) {
    updateKey = 'update-' + version.latest
  }
  const downKey =
    'down-' +
    unexplained
      .map(function (service) {
        const resolved = stillDown.get(service.id)
        if (resolved) {
          return service.id + '@' + resolved.incident_id
        }
        return service.id
      })
      .sort()
      .join(',')
  const certKey =
    'cert-' +
    expiring
      .map(function (service) {
        return service.id + '@' + service.cert_expires_at
      })
      .sort()
      .join(',')
  const showUpdate = updateKey !== '' && !dismissed.includes(updateKey)
  const needIncident: string[] = []
  if (can(user, 'incidents.create')) {
    for (const service of unexplained) {
      if (!stillDown.has(service.id) || !can(user, 'incidents.update')) {
        needIncident.push('service=' + encodeURIComponent(service.id))
      }
    }
  }
  let createClass = 'button-primary'
  if (needIncident.length > 1) {
    createClass = 'button-secondary'
  }
  const showDown = unexplained.length > 0 && !dismissed.includes(downKey)
  const showCerts = expiring.length > 0 && !dismissed.includes(certKey)

  let statusTone = 'green'
  let statusIcon = <Check size={22} />
  let statusTitle = 'All systems operational'
  let statusText = services.length + ' services, all online'
  if (services.length === 1) {
    statusText = 'Your service is online'
  }
  const inMaintenance = new Set<string>()
  for (const item of inProgress) {
    for (const serviceId of item.affected_services || []) {
      inMaintenance.add(serviceId)
    }
  }
  const realDown: ServiceStatus[] = []
  const maintenanceDown: ServiceStatus[] = []
  for (const service of down) {
    if (inMaintenance.has(service.id)) {
      maintenanceDown.push(service)
    } else {
      realDown.push(service)
    }
  }
  if (maintenanceDown.length > 0) {
    statusTone = 'blue'
    statusIcon = <Tool size={20} />
    statusTitle = maintenanceDown.length + ' of ' + services.length + ' services in maintenance'
    statusText = maintenanceDown
      .map(function (service) {
        return service.name
      })
      .join(', ')
  }
  if (realDown.length > 0) {
    statusTone = 'red'
    statusIcon = <AlertSmall size={32} />
    statusTitle = realDown.length + ' of ' + services.length + ' services down'
    statusText = realDown
      .map(function (service) {
        return service.name
      })
      .join(', ')
  }
  if (services.length === 0) {
    statusTone = 'gray'
    statusIcon = <Server size={20} />
    statusTitle = 'No services yet'
    statusText = 'Add a service to start monitoring'
  }

  let onlineCount = 0
  for (const service of services) {
    if (service.status === 'online') {
      onlineCount = onlineCount + 1
    }
  }
  let upTone = 'green'
  let upKind: GlyphKind = 'check'
  if (realDown.length > 0) {
    upTone = 'red'
    upKind = 'alert'
  }

  let responseTotal = 0
  let responseCount = 0
  for (const series of dashboard.response_times) {
    for (const point of series.points) {
      if (point.avg_ms !== null) {
        responseTotal = responseTotal + point.avg_ms
        responseCount = responseCount + 1
      }
    }
  }
  let responseText = '–'
  if (responseCount > 0) {
    responseText = Math.round(responseTotal / responseCount) + ' ms'
  }

  let resolveText = 'none resolved yet'
  if (dashboard.stats.mean_minutes_to_resolve !== null) {
    resolveText = 'resolved in ' + minutesText(dashboard.stats.mean_minutes_to_resolve) + ' on average'
  }

  const responseGroups: ResponseGroup[] = []
  const otherGroup: ResponseGroup = { key: '', name: 'Other', services: [], initial: null }
  for (const service of services) {
    let group = otherGroup
    if (service.group_id) {
      let found: ResponseGroup | null = null
      for (const candidate of responseGroups) {
        if (candidate.key === service.group_id) {
          found = candidate
        }
      }
      if (!found) {
        found = { key: service.group_id, name: service.group_name || service.group_id, services: [], initial: null }
        responseGroups.push(found)
      }
      group = found
    }
    group.services.push({ id: service.id, name: service.name })
  }
  if (otherGroup.services.length > 0) {
    responseGroups.push(otherGroup)
  }
  await Promise.all(
    responseGroups.map(async function (group) {
      const ids = group.services.map(function (service) {
        return service.id
      })
      const params = new URLSearchParams({ ids: ids.join(','), range: 'day' })
      try {
        group.initial = await manageFetch<ResponseTimes>('/response-times?' + params.toString())
      } catch {
        group.initial = null
      }
    }),
  )

  return (
    <div className="manage-page">
      <PageHeader title={<>Welcome, {user.username}</>} description="How your services are doing right now." />
      <LiveRefresh url="/manage/live" types={['status']} gapMs={3000} fallbackMs={60 * 1000} />

      {can(user, 'system.view') && version && version.update_available && showUpdate && (
        <section className="update-notice">
          <div>
            <strong>AeroStatus v{version.latest} is available</strong>
            <span>
              You are on v{version.current}. Run <code>{UPDATE_COMMAND}</code> next to your docker-compose.yml to update.
            </span>
          </div>
          <div className="update-notice-actions">
            {version.release_url && (
              <a href={version.release_url} target="_blank" rel="noreferrer" className="link-button">
                What&apos;s new <ExternalLink />
              </a>
            )}
            <Link href="/manage/system?tab=updates" className="link-button">
              Version history
            </Link>
            <CopyButton text={UPDATE_COMMAND} label="Copy update command" />
            <DismissNotice noticeKey={updateKey} />
          </div>
        </section>
      )}

      {dashboard.backup_failure && (
        <section className="manage-panel dashboard-warning">
          <h2>
            <AlertTriangle size={16} /> The last backup failed
          </h2>
          <p>
            {dashboard.backup_failure.description} {formatDateTimeShort(dashboard.backup_failure.at, timezone)}.
          </p>
          <pre className="check-details">{dashboard.backup_failure.error}</pre>
          <div className="dashboard-warning-actions">
            <ArrowLink href="/manage/system?tab=backups">Open backups</ArrowLink>
            <DismissBackupWarning />
          </div>
        </section>
      )}

      <section className={'dashboard-status tone-' + statusTone}>
        <span className="dashboard-status-icon">{statusIcon}</span>
        <div className="dashboard-status-body">
          <div className="dashboard-status-text">
            <strong>{statusTitle}</strong>
            <span>{statusText}</span>
          </div>
          <a href="/" target="_blank" className="dashboard-status-link">
            View status page <ExternalLink />
          </a>
        </div>
      </section>

      <section className="dashboard-stats" aria-label="Key numbers">
        <div className="kpi-tile">
          <span className={'event-icon tone-' + upTone}>
            <StatusGlyph kind={upKind} />
          </span>
          <div>
            <span>Services up</span>
            <strong>
              {onlineCount}
              <small> / {services.length}</small>
            </strong>
            <small>online right now</small>
          </div>
        </div>
        <div className="kpi-tile">
          <span className="event-icon tone-blue">
            <StatusGlyph kind="gauge" />
          </span>
          <div>
            <span>Avg. response</span>
            <strong>{responseText}</strong>
            <small>all services, last 24 hours</small>
          </div>
        </div>
        {canIncidents && (
          <div className="kpi-tile">
            <span className="event-icon tone-amber">
              <StatusGlyph kind="alert" />
            </span>
            <div>
              <span>Incidents</span>
              <strong>{dashboard.stats.incidents}</strong>
              <small>
                last {dashboard.stats.days} days, {resolveText}
              </small>
            </div>
          </div>
        )}
        {canIncidents && (
          <div className="kpi-tile">
            <span className="event-icon tone-gray">
              <StatusGlyph kind="clock" />
            </span>
            <div>
              <span>Downtime</span>
              <strong>{minutesText(dashboard.stats.downtime_minutes)}</strong>
              <small>all services, last {dashboard.stats.days} days</small>
            </div>
          </div>
        )}
      </section>

      {(can(user, 'incidents.create') || can(user, 'incidents.update')) && showDown && (
        <section className="manage-panel dashboard-warning">
          <h2>
            <AlertTriangle size={16} /> Down without an incident
          </h2>
          <p>{downHintParts.join(' ')}</p>
          <div className="manage-list">
            {unexplained.map(function (service) {
              const resolved = stillDown.get(service.id)
              return (
                <div className="manage-list-row" key={service.id}>
                  <div>
                    <strong>{service.name}</strong>
                    {!resolved && serviceUrls.has(service.id) && <span>{serviceUrls.get(service.id)}</span>}
                    {resolved && <span>Still down after “{resolved.title}” was resolved</span>}
                  </div>
                  {resolved && can(user, 'incidents.update') && (
                    <Link href={'/manage/incidents/' + resolved.incident_id + '?reopen=1'} className="button-primary">
                      Reopen incident
                    </Link>
                  )}
                  {(!resolved || !can(user, 'incidents.update')) && can(user, 'incidents.create') && (
                    <Link href={'/manage/incidents/new?service=' + encodeURIComponent(service.id)} className={createClass}>
                      Create incident
                    </Link>
                  )}
                </div>
              )
            })}
          </div>
          <div className="dashboard-warning-actions">
            <DismissNotice noticeKey={downKey} />
            {needIncident.length > 1 && (
              <Link href={'/manage/incidents/new?' + needIncident.join('&')} className="button-primary">
                One incident for all {needIncident.length}
              </Link>
            )}
          </div>
        </section>
      )}

      {showCerts && (
        <section className="manage-panel dashboard-warning">
          <h2>
            <AlertTriangle size={16} /> Certificates run out soon
          </h2>
          <p>Renew these HTTPS certificates before they expire, or visitors get a security warning and the check fails.</p>
          <div className="manage-list">
            {expiring.map(function (service) {
              const left = new Date(service.cert_expires_at || 0).getTime() - now
              let leftText = 'Expired'
              if (left > 0) {
                leftText = 'Runs out in ' + formatDuration(left)
              }
              return (
                <Link
                  href={'/manage/services/' + encodeURIComponent(service.id)}
                  className="manage-list-row"
                  key={service.id}
                >
                  <div>
                    <strong>{service.name}</strong>
                    <span>
                      {leftText}, {formatDateTimeShort(service.cert_expires_at || '', timezone)}
                    </span>
                  </div>
                  <Arrow />
                </Link>
              )
            })}
          </div>
          <div className="dashboard-warning-actions">
            <DismissNotice noticeKey={certKey} />
          </div>
        </section>
      )}

      {canIncidents && (
        <section className="manage-panel">
          <div className="panel-heading">
            <h2>Ongoing incidents</h2>
            {can(user, 'incidents.create') && (
              <Link href="/manage/incidents/new" className="link-button">
                + New incident
              </Link>
            )}
          </div>
          {ongoing.length === 0 && <p className="manage-empty">No ongoing incidents.</p>}
          <div className="manage-list">
            {ongoing.map(function (incident) {
              let latest = ''
              if (incident.updates.length > 0) {
                latest = incident.updates[0].message
              }
              const serviceNames = affectedLabels(incident.affected_services || [], services)
              return (
                <Link href={'/manage/incidents/' + incident.id} className="manage-list-row" key={incident.id}>
                  <IncidentIcon status={incident.status} severity={incident.severity} />
                  <div>
                    <strong>{incident.title}</strong>
                    <span>
                      {serviceNames.join(', ')}, running for {formatDuration(now - new Date(incident.created_at).getTime())}
                    </span>
                    {latest && <em>{latest}</em>}
                  </div>
                  <StateBadge tone={incidentTone(incident.status, incident.severity)}>{formatStatus(incident.status)}</StateBadge>
                </Link>
              )
            })}
          </div>
        </section>
      )}

      {canMaintenance && (
        <section className="manage-panel">
          <div className="panel-heading">
            <h2>Maintenance</h2>
            {can(user, 'maintenance.create') && (
              <Link href="/manage/maintenance/new" className="link-button">
                + Schedule
              </Link>
            )}
          </div>
          {inProgress.length === 0 && upcoming.length === 0 && (
            <p className="manage-empty">Nothing in progress or planned for the next {UPCOMING_DAYS} days.</p>
          )}
          <div className="manage-list">
            {inProgress.map(function (item) {
              return (
                <Link href={'/manage/maintenance/' + item.id} className="manage-list-row" key={item.id}>
                  <MaintenanceIcon status="in_progress" />
                  <div>
                    <strong>{item.title}</strong>
                    <span>Ends in {formatDuration(new Date(item.scheduled_end).getTime() - now)}</span>
                  </div>
                  <StateBadge tone="blue">In progress</StateBadge>
                </Link>
              )
            })}
            {upcoming.map(function (item) {
              return (
                <Link href={'/manage/maintenance/' + item.id} className="manage-list-row" key={item.id}>
                  <MaintenanceIcon status="scheduled" />
                  <div>
                    <strong>{item.title}</strong>
                    <span>
                      Starts in {formatDuration(new Date(item.scheduled_start).getTime() - now)},{' '}
                      {formatDateTimeShort(item.scheduled_start, timezone)}
                    </span>
                  </div>
                  <StateBadge tone="amber">Scheduled</StateBadge>
                </Link>
              )
            })}
          </div>
        </section>
      )}

      <section className="manage-panel">
        <div className="panel-heading">
          <h2>Response time</h2>
          {canServices && (
            <ArrowLink href="/manage/services">Services</ArrowLink>
          )}
        </div>
        <ResponseGroups groups={responseGroups} timezone={timezone} />
      </section>

      {activity && (
        <section className="manage-panel">
          <div className="panel-heading">
            <h2>Recent activity</h2>
            <ArrowLink href="/manage/activity">View all</ArrowLink>
          </div>
          {activity.entries.length === 0 && <p className="manage-empty">No changes yet.</p>}
          <ActivityList entries={activity.entries} timezone={timezone} showIp={false} />
        </section>
      )}
    </div>
  )
}
