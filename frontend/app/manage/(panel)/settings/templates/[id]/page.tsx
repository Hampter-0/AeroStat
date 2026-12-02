import { notFound, redirect } from 'next/navigation'
import BackLink from '@/components/BackLink'
import PageHeader from '@/components/manage/PageHeader'
import TemplateEditor from '@/components/manage/settings/TemplateEditor'
import { can, manageFetch, requireUser } from '@/lib/manage'
import type { TemplatesView } from '@/lib/notifications'

export const metadata = {
  title: 'Edit message template',
}

export default async function EditTemplatePage({ params }: { params: Promise<{ id: string }> }) {
  const user = await requireUser()
  if (!can(user, 'settings.notifications')) {
    redirect('/manage')
  }

  const { id } = await params
  const data = await manageFetch<TemplatesView>('/notifications/templates')
  const template = data.templates.find(function (item) {
    return item.id === id
  })
  if (!template) {
    notFound()
  }

  let description = 'A notification about services, incidents or maintenance, sent to your channels and by email.'
  if (template.account) {
    description = 'An email about someone’s own account, sent only to that person.'
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/settings?tab=notifications" label="Message templates" />
      <PageHeader title={'Edit ' + template.label.toLowerCase()} description={description} />
      <TemplateEditor key={template.id} template={template} />
    </div>
  )
}
