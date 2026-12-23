'use client'

import Link from 'next/link'
import StatusGlyph from '@/components/StatusGlyph'
import { GripVertical } from '@/components/icons'
import { checkTypeInfo, intervalLabel, type ManageService } from '@/lib/services'

export interface ServiceStats {
  uptime: number
  avgMs: number
  checks: number
}

function targetText(service: ManageService): string {
  let text = service.url
  const short = checkTypeInfo(service.check_type).short
  if (short) {
    text = short + ' ' + service.url
  }
  if (service.check_type === 'dns') {
    let record = 'A'
    if (service.dns_record_type) {
      record = service.dns_record_type
    }
    text = 'DNS ' + record + ' ' + service.url
  }
  return text.trim()
}

function StatsCell({ stats }: { stats: ServiceStats | undefined }) {
  if (!stats || stats.checks === 0) {
    return (
      <div className="service-stats">
        <span>No data yet</span>
      </div>
    )
  }
  return (
    <div className="service-stats" title="Last 60 days">
      <span>
        <b>{stats.uptime}%</b> uptime
      </span>
      <span>
        <b>{stats.avgMs} ms</b> avg
      </span>
    </div>
  )
}

export interface RowSortable {
  setNodeRef: (element: HTMLElement | null) => void
  style: React.CSSProperties
  rowProps: Record<string, unknown>
  handleProps: Record<string, unknown>
  dragging: boolean
}

export default function ServiceListRow({
  service,
  groupKey,
  status,
  stats,
  selectable,
  selected,
  onSelect,
  sortable,
  overlayCount,
}: {
  service: ManageService
  groupKey: string
  status: string | null | undefined
  stats: ServiceStats | undefined
  selectable: boolean
  selected: boolean
  onSelect: (id: string, checked: boolean, shift: boolean) => void
  sortable: RowSortable | null
  overlayCount: number
}) {
  let statusClass = 'live-check pending'
  let statusLabel = 'Not checked yet'
  let statusIcon = <StatusGlyph kind="pending" size={20} />
  if (service.paused_at) {
    statusLabel = 'Paused'
    statusIcon = <StatusGlyph kind="pause" size={20} />
  } else if (status === 'online' && service.server_warnings.length > 0) {
    statusClass = 'live-check slow'
    statusLabel = 'Online, ' + service.server_warnings.join(', ')
    statusIcon = <StatusGlyph kind="alert" size={20} />
  } else if (status === 'online') {
    statusClass = 'live-check'
    statusLabel = 'Online'
    statusIcon = <StatusGlyph kind="check" size={20} />
  } else if (status === 'offline') {
    statusClass = 'live-check down'
    statusLabel = 'Down'
    statusIcon = <StatusGlyph kind="alert" size={20} />
  }

  let className = 'service-row board-row'
  if (selected) {
    className = className + ' selected'
  }
  if (sortable && sortable.dragging) {
    className = className + ' dragging'
  }
  if (overlayCount > 0) {
    className = className + ' drag-overlay'
  }

  function changeSelected(event: React.MouseEvent<HTMLInputElement>) {
    onSelect(service.id, event.currentTarget.checked, event.shiftKey)
  }

  function rowClick(event: React.MouseEvent<HTMLDivElement>) {
    if (!selectable) {
      return
    }
    if (!event.ctrlKey && !event.metaKey && !event.shiftKey) {
      return
    }
    const element = event.target as HTMLElement
    if (element.closest('input, button')) {
      return
    }
    event.preventDefault()
    let checked = !selected
    if (event.shiftKey) {
      checked = true
    }
    onSelect(service.id, checked, event.shiftKey)
  }

  let rowRef = undefined
  let rowStyle = undefined
  let rowProps = {}
  let handleProps = {}
  if (sortable) {
    rowRef = sortable.setNodeRef
    rowStyle = sortable.style
    rowProps = sortable.rowProps
    handleProps = sortable.handleProps
  }

  return (
    <div ref={rowRef} style={rowStyle} className={className} data-service-row={service.id} data-group-key={groupKey} onClick={rowClick} {...rowProps}>
      {selectable && (
        <input
          type="checkbox"
          className="row-select"
          checked={selected}
          onClick={changeSelected}
          readOnly
          aria-label={'Select ' + service.name}
        />
      )}
      <span className={statusClass} title={statusLabel} aria-label={statusLabel}>
        {statusIcon}
      </span>
      <Link href={'/manage/services/' + encodeURIComponent(service.id)} className="service-row-main" draggable={false}>
        <strong>{service.name}</strong>
        <span>
          {targetText(service)}, {intervalLabel(service.check_interval_seconds).toLowerCase()}
          {service.paused_at && ', paused'}
          {!service.show_on_page && ', hidden from status page'}
        </span>
        {!service.paused_at && service.server_warnings.length > 0 && <span className="service-row-warning">{service.server_warnings.join(', ')}</span>}
      </Link>
      <StatsCell stats={stats} />
      {overlayCount > 1 && <span className="drag-count">{overlayCount} services</span>}
      {(sortable !== null || overlayCount > 0) && (
        <button type="button" className="drag-handle" aria-label={'Move ' + service.name} title="Drag to move" {...handleProps}>
          <GripVertical />
        </button>
      )}
    </div>
  )
}
