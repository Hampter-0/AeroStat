import Link from 'next/link'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'
import type { ServiceEvent } from '@/lib/services'
import { formatDateTimeShort, formatDuration } from '@/lib/time'

function describe(event: ServiceEvent): { kind: GlyphKind; tone: string; title: string } {
  if (event.kind === 'up') {
    return { kind: 'check', tone: 'green', title: 'Back up' }
  }
  if (event.kind === 'down') {
    let title = 'Went down'
    if (event.title) {
      title = 'Went down: ' + event.title.replace(/\.$/, '')
    }
    return { kind: 'alert', tone: 'red', title: title }
  }
  if (event.kind === 'slow') {
    return { kind: 'gauge', tone: 'amber', title: 'Slower than its limit' }
  }
  if (event.kind === 'limit') {
    return { kind: 'alert', tone: 'amber', title: event.title || 'Over a limit' }
  }
  if (event.kind === 'incident') {
    return { kind: 'alert', tone: 'amber', title: 'Incident: ' + (event.title || '') }
  }
  return { kind: 'wrench', tone: 'blue', title: 'Maintenance: ' + (event.title || '') }
}

function durationText(event: ServiceEvent): string {
  if (event.kind === 'up' || event.kind === 'down') {
    return ''
  }
  if (event.ended_at === null) {
    return 'ongoing'
  }
  return 'lasted ' + formatDuration(new Date(event.ended_at).getTime() - new Date(event.at).getTime())
}

export default function ServiceEvents({
  events,
  timezone,
  canIncidents,
  canMaintenance,
}: {
  events: ServiceEvent[]
  timezone: string
  canIncidents: boolean
  canMaintenance: boolean
}) {
  return (
    <section className="manage-panel">
      <h2>Events</h2>
      <p className="field-hint">Status changes, slow periods and server limits of the last 90 days, incidents and maintenance of the last year.</p>
      {events.length === 0 && <p className="manage-empty">Nothing happened yet.</p>}
      {events.length > 0 && (
        <div className="manage-list service-events">
          {events.map(function (event, index) {
            const info = describe(event)
            let meta = formatDateTimeShort(event.at, timezone)
            const duration = durationText(event)
            if (duration) {
              meta = meta + ', ' + duration
            }
            const body = (
              <>
                <span className={'event-icon tone-' + info.tone}>
                  <StatusGlyph kind={info.kind} />
                </span>
                <span className="service-event-main">
                  <strong>{info.title}</strong>
                  <span>{meta}</span>
                </span>
              </>
            )
            const key = event.kind + '-' + event.at + '-' + index
            if (event.kind === 'incident' && event.link_id !== null && canIncidents) {
              return (
                <Link href={'/manage/incidents/' + event.link_id} className="manage-list-row" key={key}>
                  {body}
                </Link>
              )
            }
            if (event.kind === 'maintenance' && event.link_id !== null && canMaintenance) {
              return (
                <Link href={'/manage/maintenance/' + event.link_id} className="manage-list-row" key={key}>
                  {body}
                </Link>
              )
            }
            return (
              <div className="manage-list-row" key={key}>
                {body}
              </div>
            )
          })}
        </div>
      )}
    </section>
  )
}
