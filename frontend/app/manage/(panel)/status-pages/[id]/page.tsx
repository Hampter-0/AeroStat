import { notFound, redirect } from 'next/navigation'
import BackLink from '@/components/BackLink'
import { ExternalLink } from '@/components/icons'
import DeleteForm from '@/components/manage/DeleteForm'
import PageHeader from '@/components/manage/PageHeader'
import Panel from '@/components/manage/Panel'
import AssetUploader from '@/components/manage/settings/AssetUploader'
import StatusPageForm from '@/components/manage/status-pages/StatusPageForm'
import { can, getPanelStatus, ManageApiError, manageFetch, requireUser } from '@/lib/manage'
import { pageAddress, type StatusPageDetail } from '@/lib/status-pages'
import { deleteStatusPage } from '../actions'

export const metadata = {
  title: 'Status page',
}

export default async function EditStatusPagePage({ params }: { params: Promise<{ id: string }> }) {
  const user = await requireUser()
  if (!can(user, 'status_pages.view')) {
    redirect('/manage')
  }
  const { id } = await params
  let page: StatusPageDetail | null = null
  try {
    page = await manageFetch<StatusPageDetail>('/status-pages/' + encodeURIComponent(id))
  } catch (error) {
    if (error instanceof ManageApiError && (error.status === 404 || error.status === 400)) {
      notFound()
    }
    throw error
  }
  const services = await getPanelStatus().catch(function () {
    return null
  })

  const canEdit = can(user, 'status_pages.edit')
  // Through the path, which also works while the domain isn't set up yet.
  const files = '/s/' + page.slug + '/branding/'
  let logoPreview: string | null = null
  if (page.logo_version !== null) {
    logoPreview = files + 'logo?v=' + page.logo_version
  }
  let faviconPreview: string | null = null
  if (page.favicon_version !== null) {
    faviconPreview = files + 'favicon?v=' + page.favicon_version
  }

  return (
    <div className="manage-page">
      <BackLink href="/manage/status-pages" label="Status pages" />
      <PageHeader
        title={page.name}
        description="What visitors of this page see."
        action={
          <a href={pageAddress(page)} target="_blank" rel="noopener" className="button-secondary">
            Open page
            <ExternalLink />
          </a>
        }
      />
      <StatusPageForm key={page.id + '|' + page.private + '|' + page.has_password} page={page} services={services} readOnly={!canEdit} />
      {canEdit && (
        <Panel title="Logo & favicon" intro="Without its own files this page uses those of the main status page.">
          <div className="asset-list">
            <AssetUploader
              name="logo"
              label="Logo"
              hint="Square works best. PNG, SVG, JPG or WebP, up to 1 MB."
              previewUrl={logoPreview}
              isCustom={page.logo_version !== null}
              pageId={page.id}
            />
            <AssetUploader
              name="favicon"
              label="Favicon"
              hint="The icon in the browser tab. Square PNG, SVG or ICO, up to 1 MB."
              previewUrl={faviconPreview}
              isCustom={page.favicon_version !== null}
              pageId={page.id}
            />
          </div>
        </Panel>
      )}
      {can(user, 'status_pages.delete') && (
        <Panel title="Delete status page" danger>
          <DeleteForm
            id={page.id}
            action={deleteStatusPage}
            buttonText="Delete status page"
            description="Removes the page and its subscribers. The services, incidents and maintenance stay."
            confirmText={'Delete the status page ' + page.name + '? Its address stops working and its subscribers are removed.'}
          />
        </Panel>
      )}
    </div>
  )
}
