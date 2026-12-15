'use client'

import Link from 'next/link'
import { useRouter } from 'next/navigation'
import { useRef, useState } from 'react'
import { X } from '@/components/icons'
import StatusGlyph from '@/components/StatusGlyph'
import Pagination from '@/components/manage/Pagination'
import PerPageSelect from '@/components/manage/PerPageSelect'
import SearchField from '@/components/manage/SearchField'
import Table from '@/components/manage/Table'
import {
  CHECK_LOG_DEFAULT_PER_PAGE,
  CHECK_LOG_PER_PAGE_OPTIONS,
  CHECK_LOG_STATUSES,
  checkLogHref,
  type CheckLog,
  type CheckLogEntry,
  type CheckLogQuery,
} from '@/lib/checks'
import { formatDateTimeShort } from '@/lib/time'

function statusText(status: string): string {
  if (status === 'online') {
    return 'Up'
  }
  return 'Down'
}

function responseText(entry: CheckLogEntry): string {
  let text = entry.response_time + ' ms'
  if (entry.status_code !== null) {
    text = text + ', status ' + entry.status_code
  }
  return text
}

function Row({ entry, timezone, onOpen }: { entry: CheckLogEntry; timezone: string; onOpen: (entry: CheckLogEntry) => void }) {
  const online = entry.status === 'online'
  let toneClass = 'event-icon tone-red'
  let kind: 'check' | 'x' = 'x'
  if (online) {
    toneClass = 'event-icon tone-green'
    kind = 'check'
  }

  function open() {
    onOpen(entry)
  }

  let reason = ''
  if (!online && entry.error) {
    reason = entry.error
  }

  return (
    <tr>
      <td>
        <span className="delivery-status">
          <span className={toneClass}>
            <StatusGlyph kind={kind} size={16} />
          </span>
          {statusText(entry.status)}
        </span>
      </td>
      <td className="check-log-service">{entry.service_name}</td>
      <td className="check-log-response">{responseText(entry)}</td>
      <td className="check-log-reason" title={reason}>
        {reason}
      </td>
      <td className="delivery-time">{formatDateTimeShort(entry.checked_at, timezone)}</td>
      <td className="delivery-actions">
        <button type="button" className="info-button" onClick={open} aria-label={'View the check of ' + entry.service_name} title="View">
          i
        </button>
      </td>
    </tr>
  )
}

export default function CheckLogPanel({ data, query, timezone }: { data: CheckLog; query: CheckLogQuery; timezone: string }) {
  const router = useRouter()
  const dialogRef = useRef<HTMLDialogElement>(null)
  const [open, setOpen] = useState<CheckLogEntry | null>(null)

  function show(entry: CheckLogEntry) {
    setOpen(entry)
    if (dialogRef.current) {
      dialogRef.current.showModal()
    }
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

  function go(next: CheckLogQuery) {
    router.push(checkLogHref(next), { scroll: false })
  }

  function changeService(event: React.ChangeEvent<HTMLSelectElement>) {
    go({ ...query, service: event.target.value, page: 1 })
  }

  function changeFrom(event: React.ChangeEvent<HTMLInputElement>) {
    go({ ...query, from: event.target.value, page: 1 })
  }

  function changeTo(event: React.ChangeEvent<HTMLInputElement>) {
    go({ ...query, to: event.target.value, page: 1 })
  }

  const lastPage = Math.max(1, Math.ceil(data.total / data.per_page))

  let summaryText = 'No results.'
  if (data.total > 0) {
    const first = (query.page - 1) * query.perPage + 1
    const last = first + data.entries.length - 1
    let totalText = String(data.total)
    if (data.more) {
      totalText = 'more than ' + data.total
    }
    summaryText = 'Showing ' + first + ' to ' + last + ' of ' + totalText + ' checks.'
  }

  const perPageHrefs: Record<number, string> = {}
  for (const option of CHECK_LOG_PER_PAGE_OPTIONS) {
    perPageHrefs[option] = checkLogHref({ ...query, perPage: option, page: 1 })
  }

  function pageHref(page: number): string {
    return checkLogHref({ ...query, page: page })
  }

  const kept: Record<string, string> = { tab: 'checks', service: query.service, status: query.status, from: query.from, to: query.to }
  if (query.perPage !== CHECK_LOG_DEFAULT_PER_PAGE) {
    kept.per_page = String(query.perPage)
  }

  const hasFilter = query.service !== '' || query.status !== '' || query.from !== '' || query.to !== '' || query.q !== ''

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
        <nav className="delivery-filters" aria-label="Status">
          {CHECK_LOG_STATUSES.map(function (option) {
            let className = 'delivery-filter'
            if (option.id === query.status) {
              className = className + ' active'
            }
            return (
              <Link href={checkLogHref({ ...query, status: option.id, page: 1 })} className={className} key={option.id} scroll={false}>
                {option.label}
              </Link>
            )
          })}
        </nav>
        <SearchField value={query.q} params={kept} label="Search checks" className="delivery-search" />
      </div>
      <div className="check-log-filters">
        <label>
          <span>Service</span>
          <select value={query.service} onChange={changeService}>
            <option value="">All services</option>
            {data.services.map(function (service) {
              return (
                <option value={service.id} key={service.id}>
                  {service.name}
                </option>
              )
            })}
          </select>
        </label>
        <label>
          <span>From</span>
          <input type="date" value={query.from} onChange={changeFrom} max={query.to || undefined} />
        </label>
        <label>
          <span>To</span>
          <input type="date" value={query.to} onChange={changeTo} min={query.from || undefined} />
        </label>
        {hasFilter && (
          <Link href="/manage/system?tab=checks" className="link-button check-log-clear" scroll={false}>
            Clear filters
          </Link>
        )}
      </div>
      <p className="logs-count delivery-count">Every check of every service, kept for {data.keep_days} days. Search by service, error or status code.</p>
      {bar}
      {data.entries.length === 0 && <p className="manage-empty activity-empty">No checks found.</p>}
      {data.entries.length > 0 && (
        <Table
          columns={[{ label: 'Status' }, { label: 'Service' }, { label: 'Response' }, { label: 'Reason' }, { label: 'When' }, { label: 'Actions', hidden: true }]}
          className="delivery-table check-log-table"
        >
          {data.entries.map(function (entry) {
            return <Row entry={entry} timezone={timezone} onOpen={show} key={entry.id} />
          })}
        </Table>
      )}
      {data.entries.length > 0 && bar}
      <dialog ref={dialogRef} className="activity-dialog" onClick={closeOnBackdrop} aria-label="Check">
        {open && (
          <>
            <div className="activity-dialog-head">
              <div>
                <h2>
                  {open.service_name}: {statusText(open.status)}
                </h2>
                <p>
                  {responseText(open)}, {formatDateTimeShort(open.checked_at, timezone)}
                </p>
              </div>
              <button type="button" className="icon-button" onClick={close} aria-label="Close">
                <X size={14} />
              </button>
            </div>
            {open.error && <p className="check-test failed delivery-dialog-error">{open.error}</p>}
            {open.details && <pre className="json-view">{open.details}</pre>}
            {!open.error && !open.details && <p className="check-log-empty">This check has no more details.</p>}
          </>
        )}
      </dialog>
    </section>
  )
}
