import { redirect } from 'next/navigation'
import BackLink from '@/components/BackLink'
import PageHeader from '@/components/manage/PageHeader'
import StatusPageForm from '@/components/manage/status-pages/StatusPageForm'
import { can, getPanelStatus, requireUser } from '@/lib/manage'

export const metadata = {
  title: 'Add status page',
}

export default async function NewStatusPagePage() {
  const user = await requireUser()
  if (!can(user, 'status_pages.create')) {
    redirect('/manage/status-pages')
  }
  const services = await getPanelStatus().catch(function () {
    return null
  })

  return (
    <div className="manage-page">
      <BackLink href="/manage/status-pages" label="Status pages" />
      <PageHeader title="Add status page" description="It is online as soon as you save it." />
      <StatusPageForm page={null} services={services} readOnly={false} />
    </div>
  )
}
