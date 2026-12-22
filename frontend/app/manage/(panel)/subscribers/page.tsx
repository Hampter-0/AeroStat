import Link from 'next/link'
import { redirect } from 'next/navigation'
import PageHeader from '@/components/manage/PageHeader'
import Pagination from '@/components/manage/Pagination'
import PerPageSelect from '@/components/manage/PerPageSelect'
import SearchField from '@/components/manage/SearchField'
import Table from '@/components/manage/Table'
import RemoveSubscriber from '@/components/manage/subscribers/RemoveSubscriber'
import SubscribeSwitch from '@/components/manage/subscribers/SubscribeSwitch'
import SubscriberEvents from '@/components/manage/subscribers/SubscriberEvents'
import { getSiteConfig } from '@/lib/branding'
import { can, manageFetch, requireUser } from '@/lib/manage'
import {
  SUBSCRIBER_DEFAULT_PER_PAGE,
  SUBSCRIBER_PER_PAGE_OPTIONS,
  subscribersApiPath,
  subscribersHref,
  type SubscriberList,
  type SubscriberQuery,
} from '@/lib/subscribers'
import { formatDateTimeShort } from '@/lib/time'

export const metadata = {
  title: 'Subscribers',
}

interface SearchParams {
  q?: string
  per_page?: string
  page?: string
}

function readQuery(params: SearchParams): SubscriberQuery {
  let perPage = SUBSCRIBER_DEFAULT_PER_PAGE
  const wanted = Number(params.per_page)
  if (SUBSCRIBER_PER_PAGE_OPTIONS.includes(wanted)) {
    perPage = wanted
  }
  let page = 1
  if (params.page && /^\d+$/.test(params.page) && Number(params.page) > 0) {
    page = Number(params.page)
  }
  let q = ''
  if (params.q) {
    q = params.q.trim().slice(0, 100)
  }
  return { q: q, perPage: perPage, page: page }
}

export default async function SubscribersPage({ searchParams }: { searchParams: Promise<SearchParams> }) {
  const user = await requireUser()
  if (!can(user, 'subscribers.view')) {
    redirect('/manage')
  }
  const { timezone } = await getSiteConfig()
  const query = readQuery(await searchParams)
  const data = await manageFetch<SubscriberList>(subscribersApiPath(query))

  const lastPage = Math.max(1, Math.ceil(data.total / query.perPage))
  if (query.page > lastPage) {
    redirect(subscribersHref({ ...query, page: lastPage }))
  }

  const missing: string[] = []
  if (!data.mail_ready) {
    missing.push('email')
  }
  if (!data.url_ready) {
    missing.push('the status page address')
  }
  let verb = 'are'
  if (missing.length === 1) {
    verb = 'is'
  }

  let summaryText = 'No results.'
  if (data.total > 0) {
    const first = (query.page - 1) * query.perPage + 1
    const last = first + data.subscribers.length - 1
    summaryText = 'Showing ' + first + ' to ' + last + ' of ' + data.total + '. ' + data.confirmed + ' confirmed.'
  }

  const perPageHrefs: Record<number, string> = {}
  for (const option of SUBSCRIBER_PER_PAGE_OPTIONS) {
    perPageHrefs[option] = subscribersHref({ ...query, perPage: option, page: 1 })
  }

  function pageHref(page: number): string {
    return subscribersHref({ ...query, page: page })
  }

  const kept: Record<string, string> = {}
  if (query.perPage !== SUBSCRIBER_DEFAULT_PER_PAGE) {
    kept.per_page = String(query.perPage)
  }

  const canDelete = can(user, 'subscribers.delete')
  let emptyText = 'Nobody has subscribed yet.'
  if (query.q) {
    emptyText = 'No subscribers match your search.'
  }

  const columns = [{ label: 'Email' }, { label: 'Gets' }, { label: 'Status' }, { label: 'Signed up' }]
  if (data.has_pages) {
    columns.push({ label: 'Status page' })
  }

  return (
    <div className="manage-page">
      <PageHeader
        title="Subscribers"
        description="People who get updates from the status page by email."
        variant="activity-header"
        action={<SearchField value={query.q} params={kept} label="Search subscribers" />}
      />

      <section className="manage-panel">
        <SubscribeSwitch enabled={data.enabled} ready={missing.length === 0} canEdit={can(user, 'subscribers.edit')} />
        {missing.length > 0 && (
          <p className="subscribe-missing">
            The button only shows once {missing.join(' and ')} {verb} set up.{' '}
            {!data.mail_ready && <Link href="/manage/settings?tab=email">Set up email</Link>}
            {!data.mail_ready && !data.url_ready && ' - '}
            {!data.url_ready && <Link href="/manage/settings?tab=general">Set the status page address</Link>}
          </p>
        )}
      </section>

      <section className="manage-panel">
        <SubscriberEvents events={data.events} canEdit={can(user, 'subscribers.edit')} />
      </section>

      <section className="manage-panel activity-panel">
        <div className="activity-bar">
          <p>{summaryText}</p>
          <div className="activity-bar-controls">
            <PerPageSelect value={query.perPage} hrefs={perPageHrefs} />
            <Pagination page={query.page} lastPage={lastPage} hrefFor={pageHref} />
          </div>
        </div>
        {data.subscribers.length === 0 && <p className="manage-empty activity-empty">{emptyText}</p>}
        {data.subscribers.length > 0 && (
          <Table
            className="subscriber-table"
            columns={[...columns, { label: 'Actions', hidden: true }]}
          >
            {data.subscribers.map(function (subscriber) {
              let gets = 'Everything'
              if (subscriber.groups !== null) {
                gets = subscriber.groups.join(', ')
                if (gets === '') {
                  gets = 'Nothing (its groups were removed)'
                }
              }
              let status = <span className="subscriber-status waiting">Waiting for confirmation</span>
              if (subscriber.confirmed_at) {
                status = <span className="subscriber-status">Confirmed</span>
              }
              return (
                <tr key={subscriber.id}>
                  <td className="subscriber-email">{subscriber.email}</td>
                  <td className="subscriber-gets">{gets}</td>
                  <td>{status}</td>
                  <td className="activity-when">
                    <time dateTime={subscriber.created_at}>{formatDateTimeShort(subscriber.created_at, timezone)}</time>
                  </td>
                  {data.has_pages && <td className="table-muted">{subscriber.page || 'Main'}</td>}
                  <td className="subscriber-actions">{canDelete && <RemoveSubscriber id={subscriber.id} email={subscriber.email} />}</td>
                </tr>
              )
            })}
          </Table>
        )}
      </section>
    </div>
  )
}
