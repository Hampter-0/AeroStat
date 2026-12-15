import Link from 'next/link'
import { redirect } from 'next/navigation'
import StatusGlyph from '@/components/StatusGlyph'
import AddGroupForm from '@/components/manage/services/AddGroupForm'
import CheckNowButton from '@/components/manage/services/CheckNowButton'
import GroupHeader from '@/components/manage/services/GroupHeader'
import MoveButtons from '@/components/manage/services/MoveButtons'
import { getUptime } from '@/lib/api'
import { can, manageFetch, requireUser, getPanelStatus } from '@/lib/manage'
import { checkTypeInfo, intervalLabel, type ManageService, type ManageServicesResponse } from '@/lib/services'
import { moveService } from './actions'
import PageHeader from '@/components/manage/PageHeader'

export const metadata = {
  title: 'Services',
}

function targetText(service: ManageService): string {
  let text = service.url
  const short = checkTypeInfo(service.check_type).short
  if (short) {
    text = short + ' ' + service.url
  }
  if (service.check_type === 'dns') {
    let record = 'A'
    if (service.dns_record_type) {
      record = service.dns_record_type
    }
    text = 'DNS ' + record + ' ' + service.url
  }
  return text.trim()
}

interface ServiceStats {
  uptime: number
  avgMs: number
  checks: number
}

function ServiceRows({
  services,
  liveStatus,
  stats,
  canMove,
}: {
  services: ManageService[]
  liveStatus: Map<string, string | null>
  stats: Map<string, ServiceStats>
  canMove: boolean
}) {
  if (services.length === 0) {
    return <p className="manage-empty">No services in this group yet.</p>
  }

  return (
    <div className="manage-list">
      {services.map(function (service, index) {
        let statusClass = 'event-icon tone-gray'
        let statusLabel = 'Not checked yet'
        let statusIcon = <StatusGlyph kind="pending" />
        const status = liveStatus.get(service.id)
        if (service.paused_at) {
          statusClass = 'event-icon tone-gray'
          statusLabel = 'Paused'
          statusIcon = <StatusGlyph kind="pause" />
        } else if (status === 'online') {
          statusClass = 'event-icon tone-green'
          statusLabel = 'Online'
          statusIcon = <StatusGlyph kind="check" />
        } else if (status === 'offline') {
          statusClass = 'event-icon tone-red'
          statusLabel = 'Down'
          statusIcon = <StatusGlyph kind="alert" />
        }

        return (
          <div className="manage-list-row service-row" key={service.id}>
            <span className={statusClass} title={statusLabel} aria-label={statusLabel}>
              {statusIcon}
            </span>
            <Link href={'/manage/services/' + encodeURIComponent(service.id)} className="service-row-main">
              <strong>{service.name}</strong>
              <span>
                {targetText(service)}, {intervalLabel(service.check_interval_seconds).toLowerCase()}
                {service.paused_at && ', paused'}
                {!service.show_on_page && ', hidden from status page'}
              </span>
            </Link>
            <ServiceStatsCell stats={stats.get(service.id)} />
            {canMove && (
              <MoveButtons
                id={service.id}
                label={service.name}
                isFirst={index === 0}
                isLast={index === services.length - 1}
                action={moveService}
              />
            )}
          </div>
        )
      })}
    </div>
  )
}

function ServiceStatsCell({ stats }: { stats: ServiceStats | undefined }) {
  if (!stats || stats.checks === 0) {
    return (
      <div className="service-stats">
        <span>No data yet</span>
      </div>
    )
  }
  return (
    <div className="service-stats" title="Last 60 days">
      <span>
        <b>{stats.uptime}%</b> uptime
      </span>
      <span>
        <b>{stats.avgMs} ms</b> avg
      </span>
    </div>
  )
}

export default async function ManageServicesPage() {
  const user = await requireUser()
  if (!can(user, 'services.view')) {
    redirect('/manage')
  }

  const data = await manageFetch<ManageServicesResponse>('/services')
  const status = await getPanelStatus()
  const canCreate = can(user, 'services.create')
  const canEdit = can(user, 'services.edit')
  const canEditGroups = can(user, 'groups.edit')
  const canDeleteGroups = can(user, 'groups.delete')

  const liveStatus = new Map<string, string | null>()
  for (const service of status) {
    liveStatus.set(service.id, service.status)
  }

  const stats = new Map<string, ServiceStats>()
  const uptimes = await Promise.all(
    data.services.map(function (service) {
      return getUptime(service.id).catch(function () {
        return null
      })
    })
  )
  for (const uptime of uptimes) {
    if (uptime) {
      stats.set(uptime.service_id, {
        uptime: uptime.uptime_percent,
        avgMs: uptime.avg_response_time_ms,
        checks: uptime.total_checks,
      })
    }
  }

  const servicesByGroup = new Map<string, ManageService[]>()
  const ungrouped: ManageService[] = []
  for (const service of data.services) {
    if (service.group_id) {
      if (!servicesByGroup.has(service.group_id)) {
        servicesByGroup.set(service.group_id, [])
      }
      servicesByGroup.get(service.group_id)!.push(service)
    } else {
      ungrouped.push(service)
    }
  }

  return (
    <div className="manage-page">
      <PageHeader
        title="Services"
        description="What AeroStat checks, grouped the way visitors see it on the status page."
        action={
          <div className="header-actions">
            {can(user, 'services.check') && <CheckNowButton />}
            {canCreate && (
              <Link href="/manage/services/new" className="button-primary">
                Add service
              </Link>
            )}
          </div>
        }
      />

      {data.groups.map(function (group, index) {
        let services: ManageService[] = []
        if (servicesByGroup.has(group.id)) {
          services = servicesByGroup.get(group.id)!
        }
        return (
          <section className="manage-panel" key={group.id + '-' + group.name}>
            <GroupHeader
              id={group.id}
              name={group.name}
              notifyTogether={group.notify_together}
              resendMinutes={group.resend_minutes}
              showOnPage={group.show_on_page}
              openByDefault={group.open_by_default}
              serviceCount={services.length}
              isFirst={index === 0}
              isLast={index === data.groups.length - 1}
              canEdit={canEditGroups}
              canDelete={canDeleteGroups}
            />
            <ServiceRows services={services} liveStatus={liveStatus} stats={stats} canMove={canEdit} />
            {canCreate && (
              <Link href={'/manage/services/new?group=' + encodeURIComponent(group.id)} className="link-button add-to-group">
                + Add service to {group.name}
              </Link>
            )}
          </section>
        )
      })}

      {ungrouped.length > 0 && (
        <section className="manage-panel">
          <div className="group-header">
            <h2>Other</h2>
          </div>
          <ServiceRows services={ungrouped} liveStatus={liveStatus} stats={stats} canMove={canEdit} />
        </section>
      )}

      {can(user, 'groups.create') && (
        <section className="manage-panel">
          <h2>Add group</h2>
          <AddGroupForm />
        </section>
      )}
    </div>
  )
}
