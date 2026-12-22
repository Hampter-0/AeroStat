import { redirect } from 'next/navigation'
import IncidentForm from '@/components/manage/incidents/IncidentForm'
import { getSiteConfig } from '@/lib/branding'
import { can, requireUser, getPanelStatus } from '@/lib/manage'
import PageHeader from '@/components/manage/PageHeader'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'New incident',
}

export default async function NewIncidentPage({ searchParams }: { searchParams: Promise<{ service?: string | string[] }> }) {
  const user = await requireUser()
  if (!can(user, 'incidents.create')) {
    redirect('/manage')
  }

  const services = await getPanelStatus()
  const { timezone } = await getSiteConfig()
  const { service } = await searchParams
  let requested: string[] = []
  if (Array.isArray(service)) {
    requested = service
  } else if (service) {
    requested = [service]
  }
  const preselected: string[] = []
  for (const candidate of services) {
    if (requested.includes(candidate.id)) {
      preselected.push(candidate.id)
    }
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/incidents" label="Incidents" />
      <PageHeader title="New incident" description="It shows up on the status page as soon as you create it. Fill in Ended at to add one that is already over." />
      <section className="manage-panel">
        <IncidentForm services={services} incident={null} timezone={timezone} preselected={preselected} />
      </section>
    </div>
  )
}
