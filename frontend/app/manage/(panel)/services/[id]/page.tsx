import Link from 'next/link'
import { headers } from 'next/headers'
import { notFound, redirect } from 'next/navigation'
import DeleteForm from '@/components/manage/DeleteForm'
import StatusGlyph from '@/components/StatusGlyph'
import BadgeCard from '@/components/manage/services/BadgeCard'
import ClearHistoryForm from '@/components/manage/services/ClearHistoryForm'
import CloneButton from '@/components/manage/services/CloneButton'
import ServiceEvents from '@/components/manage/services/ServiceEvents'
import ServiceResponseChart from '@/components/manage/services/ServiceResponseChart'
import ServerOverview from '@/components/manage/services/ServerOverview'
import ServiceChecks from '@/components/manage/services/ServiceChecks'
import ServiceForm from '@/components/manage/services/ServiceForm'
import PauseCard from '@/components/manage/services/PauseCard'
import AlertCard from '@/components/manage/services/AlertCard'
import PushCard from '@/components/manage/services/PushCard'
import type { DockerHostsResponse } from '@/lib/docker'
import { getSiteConfig } from '@/lib/branding'
import { can, manageFetch, requireUser } from '@/lib/manage'
import { checkTypeInfo, checkTypeLabel, intervalLabel, type ManageService, type ManageServicesResponse, type ServiceOverview } from '@/lib/services'
import type { ServerFigures } from '@/lib/server-figures'
import type { ResponseTimes } from '@/lib/types'
import { currentTimeMs, formatDateTimeShort, formatDayLong } from '@/lib/time'
import { deleteService } from '../actions'
import PageHeader from '@/components/manage/PageHeader'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'Service',
}

const TABS = [
  { id: 'overview', label: 'Overview' },
  { id: 'settings', label: 'Settings' },
]

function describeLimits(service: ManageService): string {
  const parts: string[] = []
  if (service.cpu_limit !== null) {
    parts.push('CPU ' + service.cpu_limit + '%')
  }
  if (service.memory_limit !== null) {
    parts.push('memory ' + service.memory_limit + '%')
  }
  if (service.disk_limit !== null) {
    parts.push('disk ' + service.disk_limit + '%')
  }
  if (service.temperature_limit !== null) {
    parts.push('temperature ' + service.temperature_limit + ' °C')
  }
  return parts.join(', ')
}

async function loadServer(path: string, checkType: string): Promise<ServerFigures | null> {
  if (checkType !== 'server') {
    return null
  }
  try {
    return await manageFetch<ServerFigures>(path + '/server?range=day')
  } catch {
    return null
  }
}

function percentText(value: number | null): string {
  if (value === null) {
    return '–'
  }
  if (value >= 99.995) {
    return '100%'
  }
  return value.toFixed(2) + '%'
}

function UptimeTile({ label, value, note }: { label: string; value: number | null; note: string }) {
  let tone = 'gray'
  let kind: 'check' | 'alert' | 'pending' = 'pending'
  if (value !== null && value >= 99) {
    tone = 'green'
    kind = 'check'
  } else if (value !== null) {
    tone = 'amber'
    kind = 'alert'
  }
  return (
    <div className="kpi-tile">
      <span className={'event-icon tone-' + tone}>
        <StatusGlyph kind={kind} />
      </span>
      <div>
        <span>{label}</span>
        <strong>{percentText(value)}</strong>
        <small>{note}</small>
      </div>
    </div>
  )
}

export default async function EditServicePage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>
  searchParams: Promise<{ tab?: string }>
}) {
  const user = await requireUser()
  if (!can(user, 'services.view')) {
    redirect('/manage')
  }

  const { id } = await params
  const { tab } = await searchParams
  let activeTab = 'overview'
  if (tab === 'settings') {
    activeTab = 'settings'
  }
  const serviceId = decodeURIComponent(id)
  const data = await manageFetch<ManageServicesResponse>('/services')
  let dockerHosts: DockerHostsResponse | null = null
  try {
    dockerHosts = await manageFetch<DockerHostsResponse>('/docker-hosts')
  } catch {
    dockerHosts = null
  }

  let service = null
  for (const candidate of data.services) {
    if (candidate.id === serviceId) {
      service = candidate
    }
  }
  if (!service) {
    notFound()
  }
  let hiddenGroup = false
  for (const group of data.groups) {
    if (group.id === service.group_id && !group.show_on_page) {
      hiddenGroup = true
    }
  }

  const { timezone } = await getSiteConfig()
  let logHref: string | null = null
  if (can(user, 'system.view')) {
    logHref = '/manage/system?tab=checks&service=' + encodeURIComponent(service.id)
  }
  let lastPushText: string | null = null
  if (service.last_push_at) {
    lastPushText = formatDateTimeShort(service.last_push_at, timezone)
  }
  let pausedText: string | null = null
  if (service.paused_at) {
    pausedText = formatDateTimeShort(service.paused_at, timezone)
  }
  let certificateText: string | null = null
  if (service.cert_expires_at) {
    certificateText = formatDateTimeShort(service.cert_expires_at, timezone)
  }

  const targetLabel = checkTypeInfo(service.check_type).target
  let dockerHostName = 'This server'
  if (dockerHosts && service.docker_host_id !== null) {
    for (const host of dockerHosts.hosts) {
      if (host.id === service.docker_host_id) {
        dockerHostName = host.name
      }
    }
  }

  let keywordText = ''
  if (service.keyword) {
    keywordText = '“' + service.keyword + '” must be on the page'
    if (service.keyword_absent) {
      keywordText = '“' + service.keyword + '” must not be on the page'
    }
  }

  const limitsText = describeLimits(service)

  const requestHeaders = await headers()
  let host = requestHeaders.get('x-forwarded-host')
  if (!host) {
    host = requestHeaders.get('host')
  }
  let protocol = requestHeaders.get('x-forwarded-proto')
  if (!protocol) {
    protocol = 'http'
  }
  let baseUrl = ''
  if (host) {
    baseUrl = protocol.split(',')[0].trim() + '://' + host.split(',')[0].trim()
  }

  let overview: ServiceOverview | null = null
  let responseTimes: ResponseTimes | null = null
  let server: ServerFigures | null = null
  if (activeTab === 'overview') {
    const path = '/services/' + encodeURIComponent(service.id)
    const loaded = await Promise.all([
      manageFetch<ServiceOverview>(path + '/overview').catch(function () {
        return null
      }),
      manageFetch<ResponseTimes>(path + '/response-times?range=day').catch(function () {
        return null
      }),
      loadServer(path, service.check_type),
    ])
    overview = loaded[0]
    responseTimes = loaded[1]
    server = loaded[2]
  }

  let yearNote = 'last 365 days'
  let avgText = '–'
  let checksNote = 'no checks in the last 24 hours'
  if (overview) {
    const first = overview.uptime.first_check
    if (first && currentTimeMs() - new Date(first).getTime() < 360 * 24 * 60 * 60 * 1000) {
      yearNote = 'since ' + formatDayLong(first, timezone)
    }
    if (overview.uptime.avg_ms_day !== null) {
      avgText = Math.round(overview.uptime.avg_ms_day) + ' ms'
    }
    if (overview.uptime.checks_day > 0) {
      checksNote = 'from ' + overview.uptime.checks_day + ' checks in the last 24 hours'
    }
  }

  let headerAction: React.ReactNode = undefined
  if (can(user, 'services.create')) {
    headerAction = <CloneButton serviceId={service.id} />
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/services" label="Services" />
      <PageHeader
        title={service.name}
        description={<>ID <code>{service.id}</code>. Used in links and the API, it doesn&apos;t change when you rename the service.</>}
        action={headerAction}
      />
      <nav className="settings-tabs" aria-label="Service sections">
        {TABS.map(function (option) {
          let className = ''
          if (option.id === activeTab) {
            className = 'active'
          }
          return (
            <Link href={'/manage/services/' + encodeURIComponent(service.id) + '?tab=' + option.id} className={className} key={option.id}>
              {option.label}
            </Link>
          )
        })}
      </nav>

      {activeTab === 'overview' && overview && (
        <section className="dashboard-stats" aria-label="Uptime">
          <UptimeTile label="Uptime, 24 hours" value={overview.uptime.uptime_day} note={checksNote} />
          <UptimeTile label="Uptime, 30 days" value={overview.uptime.uptime_month} note="share of checks that were up" />
          <UptimeTile label="Uptime, 1 year" value={overview.uptime.uptime_year} note={yearNote} />
          <div className="kpi-tile">
            <span className="event-icon tone-blue">
              <StatusGlyph kind="gauge" />
            </span>
            <div>
              <span>Avg. response</span>
              <strong>{avgText}</strong>
              <small>checks that were up, last 24 hours</small>
            </div>
          </div>
        </section>
      )}
      {activeTab === 'overview' && server && <ServerOverview service={service} initial={server} timezone={timezone} />}
      {activeTab === 'overview' && responseTimes && (
        <div className="manage-chart">
          <ServiceResponseChart serviceId={service.id} initial={responseTimes} timezone={timezone} />
        </div>
      )}
      {activeTab === 'overview' && (
        <ServiceChecks serviceId={service.id} logHref={logHref} canTest={can(user, 'services.check') && service.check_type !== 'push' && service.check_type !== 'alert'} />
      )}
      {activeTab === 'overview' && overview && (
        <ServiceEvents
          events={overview.events}
          timezone={timezone}
          canIncidents={can(user, 'incidents.view')}
          canMaintenance={can(user, 'maintenance.view')}
        />
      )}

      {activeTab === 'settings' && can(user, 'services.edit') && <PauseCard serviceId={service.id} pausedText={pausedText} />}
      {activeTab === 'settings' && !can(user, 'services.edit') && pausedText && (
        <section className="manage-panel">
          <h2>Paused</h2>
          <p className="field-hint">Paused since {pausedText}. No checks and no alerts until someone resumes it.</p>
        </section>
      )}
      {activeTab === 'settings' && can(user, 'services.edit') && (
        <section className="manage-panel">
          <ServiceForm groups={data.groups} service={service} defaultGroupId="" certificateText={certificateText} dockerHosts={dockerHosts} pages={data.pages} />
        </section>
      )}
      {activeTab === 'settings' && !can(user, 'services.edit') && (
        <section className="manage-panel">
          <dl className="config-list">
            <div className="config-row">
              <dt>Check type</dt>
              <dd>{checkTypeLabel(service.check_type)}</dd>
            </div>
            {service.check_type !== 'push' && service.check_type !== 'alert' && (
              <div className="config-row">
                <dt>{targetLabel}</dt>
                <dd>{service.url}</dd>
              </div>
            )}
            {service.check_type === 'http' && (
              <div className="config-row">
                <dt>Expected status codes</dt>
                <dd>{service.expected_status.join(', ')}</dd>
              </div>
            )}
            {keywordText && (
              <div className="config-row">
                <dt>Keyword</dt>
                <dd>{keywordText}</dd>
              </div>
            )}
            {service.check_type === 'docker' && (
              <div className="config-row">
                <dt>Docker host</dt>
                <dd>{dockerHostName}</dd>
              </div>
            )}
            {service.check_type === 'dns' && (
              <div className="config-row">
                <dt>Record</dt>
                <dd>
                  {service.dns_record_type}
                  {service.dns_expected && ' = ' + service.dns_expected}
                </dd>
              </div>
            )}
            {limitsText && (
              <div className="config-row">
                <dt>Warns at</dt>
                <dd>{limitsText}</dd>
              </div>
            )}
            {certificateText && (
              <div className="config-row">
                <dt>Certificate valid until</dt>
                <dd>{certificateText}</dd>
              </div>
            )}
            <div className="config-row">
              <dt>Check every</dt>
              <dd>{intervalLabel(service.check_interval_seconds).toLowerCase()}</dd>
            </div>
          </dl>
        </section>
      )}
      {activeTab === 'settings' && service.check_type === 'push' && service.push_token && (
        <PushCard pushUrl={baseUrl + '/api/push/' + service.push_token} lastPushText={lastPushText} />
      )}
      {activeTab === 'settings' && service.check_type === 'alert' && service.push_token && (
        <AlertCard alertUrl={baseUrl + '/api/push/' + service.push_token} lastText={lastPushText} />
      )}
      {activeTab === 'settings' && (
        <BadgeCard serviceId={service.id} serviceName={service.name} baseUrl={baseUrl} hidden={!service.show_on_page || hiddenGroup} hasCert={service.cert_expires_at !== null} />
      )}
      {activeTab === 'settings' && can(user, 'services.delete') && (
        <section className="manage-panel danger">
          <h2>Clear check history</h2>
          <ClearHistoryForm serviceId={service.id} serviceName={service.name} />
        </section>
      )}
      {activeTab === 'settings' && can(user, 'services.delete') && (
        <section className="manage-panel danger">
          <h2>Delete service</h2>
          <DeleteForm
            id={service.id}
            action={deleteService}
            buttonText="Delete service"
            description="Removes the service and all its check history from the status page. Incidents and maintenance that mention it are kept."
            confirmText={'Delete ' + service.name + ' and all its check history? This cannot be undone.'}
          />
        </section>
      )}
    </div>
  )
}
