import Link from 'next/link'
import { redirect } from 'next/navigation'
import AddGroupForm from '@/components/manage/services/AddGroupForm'
import CheckNowButton from '@/components/manage/services/CheckNowButton'
import ServiceBoard from '@/components/manage/services/ServiceBoard'
import type { ServiceStats } from '@/components/manage/services/ServiceListRow'
import { getPanelUptime } from '@/lib/panel-api'
import { can, manageFetch, requireUser, getPanelStatus } from '@/lib/manage'
import type { ManageServicesResponse } from '@/lib/services'
import PageHeader from '@/components/manage/PageHeader'

export const metadata = {
  title: 'Services',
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

  const statuses: Record<string, string | null> = {}
  const slowIds: string[] = []
  for (const service of status) {
    statuses[service.id] = service.status
    if (typeof service.slow_ms === 'number') {
      slowIds.push(service.id)
    }
  }

  const stats: Record<string, ServiceStats> = {}
  const uptimes = await Promise.all(
    data.services.map(function (service) {
      return getPanelUptime(service.id).catch(function () {
        return null
      })
    })
  )
  for (const uptime of uptimes) {
    if (uptime) {
      stats[uptime.service_id] = {
        uptime: uptime.uptime_percent,
        avgMs: uptime.avg_response_time_ms,
        checks: uptime.total_checks,
      }
    }
  }

  const boardKey = data.groups
    .map(function (group) {
      return group.id + ':' + group.name + ':' + group.sort_order
    })
    .concat(
      data.services.map(function (service) {
        return service.id + ':' + service.group_id + ':' + service.sort_order + ':' + service.paused_at
      }),
    )
    .join('|')

  return (
    <div className="manage-page">
      <PageHeader
        title="Services"
        description="What AeroStatus checks, grouped the way visitors see it on the status page."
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

      <ServiceBoard
        key={boardKey}
        groups={data.groups}
        services={data.services}
        stats={stats}
        statuses={statuses}
        slowIds={slowIds}
        canCreate={canCreate}
        canEdit={canEdit}
        canDelete={can(user, 'services.delete')}
        canEditGroups={canEditGroups}
        canDeleteGroups={canDeleteGroups}
      />

      {can(user, 'groups.create') && (
        <section className="manage-panel">
          <h2>Add group</h2>
          <AddGroupForm />
        </section>
      )}
    </div>
  )
}
