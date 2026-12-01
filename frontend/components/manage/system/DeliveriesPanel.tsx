'use client'

import Link from 'next/link'
import { useRef, useState, useTransition } from 'react'
import { getDelivery, retryDelivery } from '@/app/manage/(panel)/system/delivery-actions'
import { ChevronLeft, ChevronRight, X } from '@/components/icons'
import StatusGlyph from '@/components/StatusGlyph'
import { useToast } from '@/components/manage/toast/Toasts'
import {
  DELIVERY_CHANNELS,
  channelLabel,
  deliveriesHref,
  type DeliveryDetail,
  type DeliveryList,
  type DeliveryQuery,
  type DeliveryRow,
} from '@/lib/deliveries'
import { formatDateTimeShort } from '@/lib/time'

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
        <iframe
          className="delivery-frame"
          title="The email as it was sent"
          sandbox=""
          srcDoc={payloadText(delivery.payload.html)}
        />
      </div>
    )
  }
  return <pre className="json-view">{JSON.stringify(delivery.payload, null, 2)}</pre>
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
      <td>
        <span className="delivery-title">{row.title}</span>
        {row.error && <small className="delivery-error">{row.error}</small>}
        {row.retry_of !== null && <small className="delivery-note">Sent again</small>}
      </td>
      <td className="delivery-target" title={row.target}>
        {row.target}
      </td>
      <td className="delivery-time">{formatDateTimeShort(row.created_at, timezone)}</td>
      <td className="delivery-actions">
        <button type="button" className="link-button" onClick={open}>
          View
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
  let failedHref = deliveriesHref({ channel: query.channel, failed: true, page: 1 })
  let failedText = 'Only failed'
  if (query.failed) {
    failedHref = deliveriesHref({ channel: query.channel, failed: false, page: 1 })
    failedText = 'Show all'
  }

  let countText = 'Nothing sent yet.'
  if (data.total === 1) {
    countText = '1 message.'
  } else if (data.total > 1) {
    countText = data.total + ' messages.'
  }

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
              <Link href={deliveriesHref({ channel: option.id, failed: query.failed, page: 1 })} className={className} key={option.id}>
                {option.label}
              </Link>
            )
          })}
        </nav>
        <Link href={failedHref} className="link-button">
          {failedText}
        </Link>
      </div>
      <p className="logs-count delivery-count">
        {countText} Every message to Discord, Slack, your webhook and by email, kept for {data.keep_days} days. Security emails
        are never stored.
      </p>
      {data.deliveries.length > 0 && (
        <div className="activity-table-wrap">
          <table className="activity-table delivery-table">
            <thead>
              <tr>
                <th>Status</th>
                <th>Channel</th>
                <th>Message</th>
                <th>To</th>
                <th>When</th>
                <th>
                  <span className="sr-only">Actions</span>
                </th>
              </tr>
            </thead>
            <tbody>
              {data.deliveries.map(function (row) {
                return <Row row={row} timezone={timezone} canRetry={canRetry} onOpen={show} key={row.id} />
              })}
            </tbody>
          </table>
        </div>
      )}
      {lastPage > 1 && (
        <nav className="pagination delivery-pagination" aria-label="Pages">
          {query.page > 1 && (
            <Link href={deliveriesHref({ ...query, page: query.page - 1 })} className="page-button" aria-label="Previous page">
              <ChevronLeft />
            </Link>
          )}
          <span className="page-button current">
            {query.page} / {lastPage}
          </span>
          {query.page < lastPage && (
            <Link href={deliveriesHref({ ...query, page: query.page + 1 })} className="page-button" aria-label="Next page">
              <ChevronRight />
            </Link>
          )}
        </nav>
      )}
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
