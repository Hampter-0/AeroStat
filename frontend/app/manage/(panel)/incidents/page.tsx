import Link from 'next/link'
import { redirect } from 'next/navigation'
import { getPanelIncidents, getPanelLabeler } from '@/lib/panel-api'
import { formatStatus } from '@/lib/format'
import { formatDateTimeShort } from '@/lib/time'
import { incidentTone } from '@/lib/incidents'
import { getSiteConfig } from '@/lib/branding'
import { can, requireUser } from '@/lib/manage'
import type { Incident } from '@/lib/types'
import CollapsiblePanel from '@/components/manage/CollapsiblePanel'
import PageHeader from '@/components/manage/PageHeader'
import StateBadge from '@/components/StateBadge'
import { IncidentIcon } from '@/components/status/EventMarker'

export const metadata = {
  title: 'Incidents',
}

function incidentRows(incidents: Incident[], labelsOf: (affected: string[] | null) => string[], timezone: string) {
  return incidents.map(function (incident) {
    const names = labelsOf(incident.affected_services)
    const meta = names.concat([formatDateTimeShort(incident.created_at, timezone)]).join(', ')
    return (
      <Link href={'/manage/incidents/' + incident.id} className="manage-list-row" key={incident.id}>
        <IncidentIcon status={incident.status} severity={incident.severity} />
        <div>
          <strong>{incident.title}</strong>
          <span>{meta}</span>
        </div>
        <StateBadge tone={incidentTone(incident.status, incident.severity)}>{formatStatus(incident.status)}</StateBadge>
      </Link>
    )
  })
}

export default async function ManageIncidentsPage() {
  const user = await requireUser()
  if (!can(user, 'incidents.view')) {
    redirect('/manage')
  }

  const incidents = await getPanelIncidents()
  const { timezone } = await getSiteConfig()
  const labelsOf = await getPanelLabeler()

  const ongoing: Incident[] = []
  const resolved: Incident[] = []
  for (const incident of incidents) {
    if (incident.status === 'resolved') {
      resolved.push(incident)
    } else {
      ongoing.push(incident)
    }
  }

  return (
    <div className="manage-page">
      <PageHeader
        title="Incidents"
        description="Report problems and keep visitors posted with updates."
        action={
          can(user, 'incidents.create') && (
            <Link href="/manage/incidents/new" className="button-primary">
              New incident
            </Link>
          )
        }
      />

      <div className="live-service-list board-list">
        <CollapsiblePanel
          id="incidents-ongoing"
          title="Ongoing"
          items={incidentRows(ongoing, labelsOf, timezone)}
          empty="No ongoing incidents. All good!"
        />
        <CollapsiblePanel
          id="incidents-resolved"
          title="Resolved"
          items={incidentRows(resolved, labelsOf, timezone)}
          empty="Nothing resolved yet."
        />
      </div>
    </div>
  )
}
