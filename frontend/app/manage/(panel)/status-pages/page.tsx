import Link from 'next/link'
import { redirect } from 'next/navigation'
import { ExternalLink, Lock } from '@/components/icons'
import PageHeader from '@/components/manage/PageHeader'
import Table from '@/components/manage/Table'
import { getSiteConfig } from '@/lib/branding'
import { can, manageFetch, requireUser } from '@/lib/manage'
import { pageAddress, type StatusPageRow } from '@/lib/status-pages'

export const metadata = {
  title: 'Status pages',
}

function shortAddress(address: string): string {
  return address.replace(/^https?:\/\//, '')
}

export default async function StatusPagesPage() {
  const user = await requireUser()
  if (!can(user, 'status_pages.view')) {
    redirect('/manage')
  }
  const pages = await manageFetch<StatusPageRow[]>('/status-pages')
  const { siteName } = await getSiteConfig()
  let openText = 'View'
  if (can(user, 'status_pages.edit')) {
    openText = 'Edit'
  }

  return (
    <div className="manage-page">
      <PageHeader
        title="Status pages"
        description="Extra status pages with their own services, look and address, like one per product or customer."
        action={
          can(user, 'status_pages.create') && (
            <Link href="/manage/status-pages/new" className="button-primary">
              Add status page
            </Link>
          )
        }
      />
      <section className="manage-panel activity-panel">
        <Table
          className="status-pages-table"
          columns={[{ label: 'Page' }, { label: 'Address' }, { label: 'Services' }, { label: 'Subscribers' }, { label: 'Edit', hidden: true }]}
        >
          <tr>
            <td>
              <strong>{siteName}</strong>
              <span className="status-page-tag">Main</span>
            </td>
            <td>
              <a href="/" target="_blank" rel="noopener" className="status-page-address">
                Open
                <ExternalLink />
              </a>
            </td>
            <td className="table-muted" colSpan={2}>
              Services that show on the main page
            </td>
            <td className="table-action">
              {can(user, 'settings.general') && (
                <Link href="/manage/settings?tab=general" className="button-secondary">
                  Settings
                </Link>
              )}
            </td>
          </tr>
          {pages.map(function (page) {
            const address = pageAddress(page)
            return (
              <tr key={page.id}>
                <td>
                  <Link href={'/manage/status-pages/' + page.id} className="status-page-name">
                    {page.name}
                  </Link>
                  {page.private && (
                    <span className="status-page-tag">
                      <Lock size={12} />
                      Private
                    </span>
                  )}
                </td>
                <td>
                  <a href={address} target="_blank" rel="noopener" className="status-page-address">
                    {shortAddress(address)}
                    <ExternalLink />
                  </a>
                </td>
                <td className="table-muted">{page.services}</td>
                <td className="table-muted">{page.subscribers}</td>
                <td className="table-action">
                  <Link href={'/manage/status-pages/' + page.id} className="button-secondary">
                    {openText}
                  </Link>
                </td>
              </tr>
            )
          })}
        </Table>
      </section>
    </div>
  )
}
