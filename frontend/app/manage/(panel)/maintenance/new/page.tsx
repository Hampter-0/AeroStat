import { redirect } from 'next/navigation'
import MaintenanceForm from '@/components/manage/maintenance/MaintenanceForm'
import { allTimezones } from '@/lib/time'
import { getSiteConfig } from '@/lib/branding'
import { can, requireUser, getPanelStatus } from '@/lib/manage'
import PageHeader from '@/components/manage/PageHeader'
import BackLink from '@/components/BackLink'

export const metadata = {
  title: 'Schedule maintenance',
}

export default async function NewMaintenancePage() {
  const user = await requireUser()
  if (!can(user, 'maintenance.create')) {
    redirect('/manage')
  }

  const services = await getPanelStatus()
  const { timezone } = await getSiteConfig()

  return (
    <div className="manage-page">
      <BackLink href="/manage/maintenance" label="Maintenance" />
      <PageHeader title="Schedule maintenance" description="It shows on the status page right away. The status follows the start and end time automatically." />
      <section className="manage-panel">
        <MaintenanceForm services={services} maintenance={null} timezone={timezone} timezones={allTimezones()} />
      </section>
    </div>
  )
}
