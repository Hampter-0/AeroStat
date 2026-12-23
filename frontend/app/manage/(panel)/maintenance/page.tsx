import Link from 'next/link'
import { redirect } from 'next/navigation'
import { getPanelLabeler, getPanelMaintenance } from '@/lib/panel-api'
import { formatStatus } from '@/lib/format'
import { formatDateTimeShort } from '@/lib/time'
import { maintenanceTone } from '@/lib/maintenance'
import { getSiteConfig } from '@/lib/branding'
import { can, requireUser } from '@/lib/manage'
import type { MaintenanceWindow } from '@/lib/types'
import CollapsiblePanel from '@/components/manage/CollapsiblePanel'
import PageHeader from '@/components/manage/PageHeader'
import StateBadge from '@/components/StateBadge'
import { MaintenanceIcon } from '@/components/status/EventMarker'

export const metadata = {
  title: 'Maintenance',
}

function maintenanceRows(items: MaintenanceWindow[], labelsOf: (affected: string[] | null) => string[], timezone: string) {
  return items.map(function (item) {
    const names = labelsOf(item.affected_services)
    const meta = names.concat([formatDateTimeShort(item.scheduled_start, timezone)]).join(', ')
    return (
      <Link href={'/manage/maintenance/' + item.id} className="manage-list-row" key={item.id}>
        <MaintenanceIcon status={item.status} />
        <div>
          <strong>{item.title}</strong>
          <span>{meta}</span>
        </div>
        <StateBadge tone={maintenanceTone(item.status)}>{formatStatus(item.status)}</StateBadge>
      </Link>
    )
  })
}

export default async function ManageMaintenancePage() {
  const user = await requireUser()
  if (!can(user, 'maintenance.view')) {
    redirect('/manage')
  }

  const items = await getPanelMaintenance()
  const { timezone } = await getSiteConfig()
  const labelsOf = await getPanelLabeler()

  const inProgress: MaintenanceWindow[] = []
  const upcoming: MaintenanceWindow[] = []
  const past: MaintenanceWindow[] = []
  for (const item of items) {
    if (item.status === 'in_progress') {
      inProgress.push(item)
    } else if (item.status === 'scheduled') {
      upcoming.push(item)
    } else {
      past.push(item)
    }
  }
  upcoming.reverse()

  return (
    <div className="manage-page">
      <PageHeader
        title="Maintenance"
        description="Plan work ahead so visitors know what to expect."
        action={
          can(user, 'maintenance.create') && (
            <Link href="/manage/maintenance/new" className="button-primary">
              Schedule maintenance
            </Link>
          )
        }
      />

      <div className="live-service-list board-list">
        {inProgress.length > 0 && (
          <CollapsiblePanel
            id="maintenance-in-progress"
            title="In progress"
            items={maintenanceRows(inProgress, labelsOf, timezone)}
            empty="Nothing in progress."
          />
        )}
        <CollapsiblePanel
          id="maintenance-upcoming"
          title="Upcoming"
          items={maintenanceRows(upcoming, labelsOf, timezone)}
          empty="Nothing planned."
        />
        <CollapsiblePanel
          id="maintenance-past"
          title="Past & cancelled"
          items={maintenanceRows(past, labelsOf, timezone)}
          empty="Nothing here yet."
        />
      </div>
    </div>
  )
}
