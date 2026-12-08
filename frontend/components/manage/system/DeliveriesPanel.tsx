'use client'

import Link from 'next/link'
import Table from '@/components/manage/Table'
import { useRef, useState, useTransition } from 'react'
import { getDelivery, retryDelivery } from '@/app/manage/(panel)/system/delivery-actions'
import { X } from '@/components/icons'
import StatusGlyph from '@/components/StatusGlyph'
import JsonBlock from '@/components/manage/JsonBlock'
import Pagination from '@/components/manage/Pagination'
import PerPageSelect from '@/components/manage/PerPageSelect'
import SearchField from '@/components/manage/SearchField'
import { useToast } from '@/components/manage/toast/Toasts'
import {
  DELIVERY_CHANNELS,
  DELIVERY_DEFAULT_PER_PAGE,
  DELIVERY_PER_PAGE_OPTIONS,
  channelLabel,
  deliveriesHref,
  type DeliveryDetail,
  type DeliveryList,
  type DeliveryQuery,
  type DeliveryRow,
} from '@/lib/deliveries'
import { formatDateTimeShort } from '@/lib/time'
import EmailFrame from '@/components/manage/EmailFrame'

function payloadText(value: unknown): string {
  if (typeof value === 'string') {
    return value
  }
  return ''
}

function DeliveryView({ delivery }: { delivery: DeliveryDetail }) {
  if (delivery.channel === 'email') {
    return (
      <div className="delivery-email">
        <dl className="delivery-meta">
          <dt>To</dt>
          <dd>{payloadText(delivery.payload.to)}</dd>
          <dt>Subject</dt>
          <dd>{payloadText(delivery.payload.subject)}</dd>
        </dl>
        <EmailFrame className="delivery-frame" title="The email as it was sent" html={payloadText(delivery.payload.html).replaceAll('src="cid:logo"', 'src="/branding/email-logo"')} />
      </div>
    )
  }
  return <JsonBlock value={delivery.payload} />
}

function Row({
  row,
  timezone,
  canRetry,
  onOpen,
}: {
  row: DeliveryRow
  timezone: string
  canRetry: boolean
  onOpen: (id: number) => void
}) {
  const [pending, startTransition] = useTransition()
  const toast = useToast()

  function open() {
    onOpen(row.id)
  }

  function retry() {
    startTransition(function () {
      retryDelivery(row.id).then(function (result) {
        if (result.error) {
          toast(result.error, 'error')
        } else {
          toast('Sent again', 'success')
        }
      })
    })
  }

  let statusClass = 'event-icon tone-green'
  let statusKind: 'check' | 'x' = 'check'
  let statusText = 'Sent'
  if (!row.ok) {
    statusClass = 'event-icon tone-red'
    statusKind = 'x'
    statusText = 'Failed'
  }

  let retryText = 'Retry'
  if (pending) {
    retryText = 'Sending…'
  }

  return (
    <tr>
      <td>
        <span className="delivery-status" title={statusText}>
          <span className={statusClass}>
            <StatusGlyph kind={statusKind} size={16} />
          </span>
          {statusText}
        </span>
      </td>
      <td>{channelLabel(row.channel)}</td>
      <td className="delivery-message">
        <span className="delivery-title" title={row.error || row.title}>
          {row.title}
        </span>
        {row.retry_of !== null && <small className="delivery-note">Sent again</small>}
      </td>
      <td className="delivery-target" title={row.target}>
        {row.target}
      </td>
      <td className="delivery-time">{formatDateTimeShort(row.created_at, timezone)}</td>
      <td className="delivery-actions">
        <button type="button" className="info-button" onClick={open} aria-label={'View: ' + row.title} title="View">
          i
        </button>
        {canRetry && !row.ok && (
          <button type="button" className="link-button" onClick={retry} disabled={pending}>
            {retryText}
          </button>
        )}
      </td>
    </tr>
  )
}

export default function DeliveriesPanel({
  data,
  query,
  timezone,
  canRetry,
}: {
  data: DeliveryList
  query: DeliveryQuery
  timezone: string
  canRetry: boolean
}) {
  const dialogRef = useRef<HTMLDialogElement>(null)
  const [open, setOpen] = useState<DeliveryDetail | null>(null)
  const toast = useToast()

  function show(id: number) {
    getDelivery(id).then(function (result) {
      if (result.error || !result.delivery) {
        toast(result.error || 'Could not open this message', 'error')
        return
      }
      setOpen(result.delivery)
      if (dialogRef.current) {
        dialogRef.current.showModal()
      }
    })
  }

  function close() {
    if (dialogRef.current) {
      dialogRef.current.close()
    }
  }

  function closeOnBackdrop(event: React.MouseEvent<HTMLDialogElement>) {
    if (event.target === dialogRef.current) {
      close()
    }
  }

  const lastPage = Math.max(1, Math.ceil(data.total / data.per_page))

  let summaryText = 'No results.'
  if (data.total > 0) {
    const first = (query.page - 1) * query.perPage + 1
    const last = first + data.deliveries.length - 1
    summaryText = 'Showing ' + first + ' to ' + last + ' of ' + data.total + ' results.'
  }

  const perPageHrefs: Record<number, string> = {}
  for (const option of DELIVERY_PER_PAGE_OPTIONS) {
    perPageHrefs[option] = deliveriesHref({ ...query, perPage: option, page: 1 })
  }

  function pageHref(page: number): string {
    return deliveriesHref({ ...query, page: page })
  }

  const kept: Record<string, string> = { tab: 'deliveries' }
  if (query.channel) {
    kept.channel = query.channel
  }
  if (query.failed) {
    kept.failed = '1'
  }
  if (query.perPage !== DELIVERY_DEFAULT_PER_PAGE) {
    kept.per_page = String(query.perPage)
  }

  const bar = (
    <div className="activity-bar">
      <p>{summaryText}</p>
      <div className="activity-bar-controls">
        <PerPageSelect value={query.perPage} hrefs={perPageHrefs} />
        <Pagination page={query.page} lastPage={lastPage} hrefFor={pageHref} />
      </div>
    </div>
  )

  return (
    <section className="manage-panel activity-panel">
      <div className="table-toolbar delivery-toolbar">
        <nav className="delivery-filters" aria-label="Channel">
          {DELIVERY_CHANNELS.map(function (option) {
            let className = 'delivery-filter'
            if (option.id === query.channel) {
              className = className + ' active'
            }
            return (
              <Link href={deliveriesHref({ ...query, channel: option.id, page: 1 })} className={className} key={option.id}>
                {option.label}
              </Link>
            )
          })}
        </nav>
        <SearchField value={query.q} params={kept} label="Search messages" className="delivery-search" />
      </div>
      <p className="logs-count delivery-count">
        Every message to Discord, Slack, your webhook and by email, kept for {data.keep_days} days. Security emails are never
        stored.
      </p>
      {bar}
      {data.deliveries.length === 0 && <p className="manage-empty activity-empty">No messages found.</p>}
      {data.deliveries.length > 0 && (
        <Table columns={[{ label: 'Status' }, { label: 'Channel' }, { label: 'Message' }, { label: 'To' }, { label: 'When' }, { label: 'Actions', hidden: true }]} className="delivery-table">
              {data.deliveries.map(function (row) {
                return <Row row={row} timezone={timezone} canRetry={canRetry} onOpen={show} key={row.id} />
              })}
        </Table>
      )}
      {data.deliveries.length > 0 && bar}
      <dialog ref={dialogRef} className="activity-dialog" onClick={closeOnBackdrop} aria-label="Message">
        {open && (
          <>
            <div className="activity-dialog-head">
              <div>
                <h2>{open.title}</h2>
                <p>
                  {channelLabel(open.channel)}, {open.target}, {formatDateTimeShort(open.created_at, timezone)}
                </p>
              </div>
              <button type="button" className="icon-button" onClick={close} aria-label="Close">
                <X size={14} />
              </button>
            </div>
            {open.error && <p className="check-test failed delivery-dialog-error">{open.error}</p>}
            <DeliveryView delivery={open} />
          </>
        )}
      </dialog>
    </section>
  )
}
