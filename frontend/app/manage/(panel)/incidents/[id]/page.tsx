import { notFound, redirect } from 'next/navigation'
import { ExternalLink } from '@/components/icons'
import DeleteForm from '@/components/manage/DeleteForm'
import IncidentForm from '@/components/manage/incidents/IncidentForm'
import MeetingPanel from '@/components/manage/incidents/MeetingPanel'
import PostUpdateForm from '@/components/manage/updates/PostUpdateForm'
import UpdateEntry from '@/components/manage/updates/UpdateEntry'
import { getPanelIncident } from '@/lib/panel-api'
import { formatStatus } from '@/lib/format'
import { formatDateTimeShort } from '@/lib/time'
import { INCIDENT_STATUSES, STATUS_HINTS, incidentTone } from '@/lib/incidents'
import { getSiteConfig } from '@/lib/branding'
import { can, requireUser, getPanelStatus, manageFetch } from '@/lib/manage'
import { deleteIncident, deleteUpdate, editUpdate, postUpdate } from '../actions'
import PageHeader from '@/components/manage/PageHeader'
import StateBadge from '@/components/StateBadge'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'Incident',
}

export default async function ManageIncidentPage({
  params,
  searchParams,
}: {
  params: Promise<{ id: string }>
  searchParams: Promise<{ reopen?: string }>
}) {
  const user = await requireUser()
  if (!can(user, 'incidents.view')) {
    redirect('/manage')
  }

  const { id } = await params
  const incident = await getPanelIncident(id)
  if (!incident) {
    notFound()
  }
  const services = await getPanelStatus()
  const { timezone } = await getSiteConfig()
  let meetingUrl: string | null = null
  try {
    const meeting = await manageFetch<{ url: string | null }>('/incidents/' + encodeURIComponent(id) + '/meeting')
    meetingUrl = meeting.url
  } catch {
    meetingUrl = null
  }

  const stillDown: string[] = []
  for (const service of services) {
    if (service.status === 'offline' && (incident.affected_services || []).includes(service.id)) {
      stillDown.push(service.name)
    }
  }
  let startStatus = incident.status
  if (incident.status === 'resolved' && (await searchParams).reopen === '1') {
    startStatus = 'investigating'
  }

  const canEdit = can(user, 'incidents.edit')
  let canDeleteUpdates = false
  if (canEdit && incident.updates.length > 1) {
    canDeleteUpdates = true
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/incidents" label="Incidents" />

      <PageHeader
        badge={<StateBadge tone={incidentTone(incident.status, incident.severity)}>{formatStatus(incident.status)}</StateBadge>}
        title={incident.title}
        description={<>Started {formatDateTimeShort(incident.created_at, timezone)}</>}
        action={
          <a href={'/incidents/' + incident.id} target="_blank" className="button-secondary">
            <ExternalLink /> View public page
          </a>
        }
      />

      {(meetingUrl !== null || (canEdit && incident.status !== 'resolved')) && (
        <section className="manage-panel">
          <h2>Team call</h2>
          <MeetingPanel incidentId={incident.id} url={meetingUrl} canEdit={canEdit} />
        </section>
      )}

      {can(user, 'incidents.update') && (
        <section className="manage-panel">
          <h2>Post an update</h2>
          {incident.status === 'resolved' && stillDown.length > 0 && (
            <p className="panel-intro">
              Still down: {stillDown.join(', ')}. Post an update with another status than Resolved to reopen this incident.
            </p>
          )}
          <PostUpdateForm
            parentId={incident.id}
            currentStatus={startStatus}
            stillDown={stillDown}
            statuses={INCIDENT_STATUSES}
            hints={STATUS_HINTS}
            action={postUpdate}
            timezone={timezone}
          />
        </section>
      )}

      <section className="manage-panel">
        <h2>Timeline</h2>
        <ol className="manage-timeline">
          {incident.updates.map(function (update) {
            return (
              <UpdateEntry
                key={update.id + '-' + update.status + '-' + update.message + '-' + update.created_at}
                parentId={incident.id}
                update={update}
                timezone={timezone}
                statuses={INCIDENT_STATUSES}
                canEdit={canEdit}
                canDelete={canDeleteUpdates}
                canMoveTime={true}
                editAction={editUpdate}
                deleteAction={deleteUpdate}
              />
            )
          })}
        </ol>
      </section>

      {canEdit && (
        <section className="manage-panel">
          <h2>Details</h2>
          <IncidentForm key={incident.created_at + '-' + incident.resolved_at} services={services} incident={incident} timezone={timezone} />
        </section>
      )}

      {can(user, 'incidents.delete') && (
        <section className="manage-panel danger">
          <h2>Delete incident</h2>
          <DeleteForm
            id={incident.id}
            action={deleteIncident}
            buttonText="Delete incident"
            description="Deleting removes the incident and its whole timeline from the status page."
            confirmText="Delete this incident and all its updates? This removes it from the status page and cannot be undone."
          />
        </section>
      )}
    </div>
  )
}
