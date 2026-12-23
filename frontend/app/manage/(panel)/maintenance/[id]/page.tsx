import { notFound, redirect } from 'next/navigation'
import { ExternalLink } from '@/components/icons'
import DeleteForm from '@/components/manage/DeleteForm'
import CancelMaintenanceForm from '@/components/manage/maintenance/CancelMaintenanceForm'
import MaintenanceForm from '@/components/manage/maintenance/MaintenanceForm'
import { allTimezones, formatDateTimeShort } from '@/lib/time'
import PostUpdateForm from '@/components/manage/updates/PostUpdateForm'
import UpdateEntry from '@/components/manage/updates/UpdateEntry'
import { getPanelMaintenanceItem } from '@/lib/panel-api'
import { formatStatus } from '@/lib/format'
import { MAINTENANCE_HINTS, MAINTENANCE_UPDATE_STATUSES, maintenanceTone } from '@/lib/maintenance'
import { getSiteConfig } from '@/lib/branding'
import { can, requireUser, getPanelStatus } from '@/lib/manage'
import {
  deleteMaintenance,
  deleteMaintenanceUpdate,
  editMaintenanceUpdate,
  postMaintenanceUpdate,
} from '../actions'
import PageHeader from '@/components/manage/PageHeader'
import StateBadge from '@/components/StateBadge'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'Maintenance',
}

export default async function ManageMaintenanceDetailPage({ params }: { params: Promise<{ id: string }> }) {
  const user = await requireUser()
  if (!can(user, 'maintenance.view')) {
    redirect('/manage')
  }

  const { id } = await params
  const maintenance = await getPanelMaintenanceItem(id)
  if (!maintenance) {
    notFound()
  }
  const services = await getPanelStatus()
  const { timezone } = await getSiteConfig()

  let isCancelled = false
  if (maintenance.status === 'cancelled') {
    isCancelled = true
  }

  const canEdit = can(user, 'maintenance.edit')

  let isOver = false
  if (maintenance.status === 'completed') {
    isOver = true
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/maintenance" label="Maintenance" />

      <PageHeader
        badge={<StateBadge tone={maintenanceTone(maintenance.status)}>{formatStatus(maintenance.status)}</StateBadge>}
        title={maintenance.title}
        description={<>{formatDateTimeShort(maintenance.scheduled_start, timezone)} – {formatDateTimeShort(maintenance.scheduled_end, timezone)}</>}
        action={
          <a href={'/maintenance/' + maintenance.id} target="_blank" className="button-secondary">
            <ExternalLink /> View public page
          </a>
        }
      />

      {can(user, 'maintenance.update') && !isCancelled && (
        <section className="manage-panel">
          <h2>Post an update</h2>
          <PostUpdateForm
            parentId={maintenance.id}
            currentStatus={maintenance.status}
            statuses={MAINTENANCE_UPDATE_STATUSES}
            hints={MAINTENANCE_HINTS}
            action={postMaintenanceUpdate}
          />
        </section>
      )}

      <section className="manage-panel">
        <h2>Timeline</h2>
        {maintenance.updates.length === 0 && <p className="manage-empty">No updates yet.</p>}
        <ol className="manage-timeline">
          {maintenance.updates.map(function (update) {
            return (
              <UpdateEntry
                key={update.id + '-' + update.status + '-' + update.message}
                parentId={maintenance.id}
                update={update}
                timezone={timezone}
                statuses={MAINTENANCE_UPDATE_STATUSES}
                canEdit={canEdit}
                canDelete={canEdit}
                editAction={editMaintenanceUpdate}
                deleteAction={deleteMaintenanceUpdate}
              />
            )
          })}
        </ol>
      </section>

      {canEdit && (
        <section className="manage-panel">
          <h2>Details</h2>
          <MaintenanceForm services={services} maintenance={maintenance} timezone={timezone} timezones={allTimezones()} />
        </section>
      )}

      {can(user, 'maintenance.cancel') && !isOver && (
        <section className="manage-panel danger">
          <h2>Cancel maintenance</h2>
          <CancelMaintenanceForm id={maintenance.id} cancelled={isCancelled} />
        </section>
      )}

      {can(user, 'maintenance.delete') && (
        <section className="manage-panel danger">
          <h2>Delete maintenance</h2>
          <DeleteForm
            id={maintenance.id}
            action={deleteMaintenance}
            buttonText="Delete maintenance"
            description="Deleting removes it and its timeline from the status page. To keep a record, cancel it instead."
            confirmText="Delete this maintenance and all its updates? This cannot be undone."
          />
        </section>
      )}
    </div>
  )
}
