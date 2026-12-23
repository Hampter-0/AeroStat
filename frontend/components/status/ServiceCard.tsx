import type { DayHistory, ServiceStatus } from '@/lib/types'
import { publicFigures, withoutResponseTimes } from '@/lib/server-figures'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'
import CheckedAgo from './CheckedAgo'
import UptimeBars from './UptimeBars'

export default function ServiceCard({
  service,
  uptimePercent,
  inMaintenance,
  days,
  dayNote,
  renderedAt,
}: {
  service: ServiceStatus
  uptimePercent: number | null
  inMaintenance: boolean
  days: DayHistory[]
  dayNote: string
  renderedAt: number
}) {
  let checkClassName = 'live-check'
  let labelClassName = ''
  let statusText = 'Operational'
  let kind: GlyphKind = 'check'
  if (service.paused) {
    checkClassName = 'live-check pending'
    labelClassName = 'pending'
    statusText = 'Paused'
    kind = 'pause'
  } else if (service.status === 'offline' && inMaintenance) {
    checkClassName = 'live-check maintenance'
    labelClassName = 'maintenance'
    statusText = 'Maintenance'
    kind = 'wrench'
  } else if (service.status === 'offline') {
    checkClassName = 'live-check down'
    labelClassName = 'down'
    statusText = 'Down'
    kind = 'alert'
  } else if (service.status === null) {
    checkClassName = 'live-check pending'
    labelClassName = 'pending'
    statusText = 'Not checked yet'
    kind = 'pending'
  } else if (typeof service.slow_ms === 'number') {
    checkClassName = 'live-check slow'
    labelClassName = 'slow'
    statusText = 'Degraded performance'
    kind = 'alert'
  }

  let responseText = ''
  if (service.status === 'online' && typeof service.response_time_ms === 'number') {
    responseText = service.response_time_ms + ' ms'
  }

  let figures: { label: string; value: string }[] = []
  let shownDays = days
  if (service.server) {
    figures = publicFigures(service.server)
    responseText = ''
    shownDays = withoutResponseTimes(days)
  }

  let uptimeText = 'No data yet'
  if (uptimePercent !== null) {
    uptimeText = uptimePercent + '% uptime'
  }

  return (
    <article className="live-service-card" id={'service-' + service.id}>
      <div className="live-service-heading">
        <div className="live-service-name">
          <span className="live-service-title">
            <span className={checkClassName} title={statusText}>
              <StatusGlyph kind={kind} size={20} />
            </span>
            {service.link && (
              <a href={service.link} className="live-service-link" target="_blank" rel="noopener noreferrer">
                <strong>{service.name}</strong>
              </a>
            )}
            {!service.link && <strong>{service.name}</strong>}
          </span>
          <span className="sr-only">{statusText}</span>
          {service.paused && <small className="live-response">Paused</small>}
          {!service.paused && service.checked_at && (
            <small className="live-response">
              {responseText && <span>{responseText} - </span>}
              <CheckedAgo checkedAt={service.checked_at} renderedAt={renderedAt} />
            </small>
          )}
        </div>
        <span className={'live-uptime ' + labelClassName}>{uptimeText}</span>
      </div>
      {figures.length > 0 && (
        <ul className="live-service-figures">
          {figures.map(function (figure) {
            return (
              <li key={figure.label}>
                {figure.label} <strong>{figure.value}</strong>
              </li>
            )
          })}
        </ul>
      )}
      {service.description && <p className="live-service-description">{service.description}</p>}
      <UptimeBars days={shownDays} dayNote={dayNote} />
    </article>
  )
}
