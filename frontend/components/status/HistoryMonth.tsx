import type { ReactNode } from 'react'
import { Calendar, Check } from '@/components/icons'
import StatusGlyph, { type GlyphKind } from '@/components/StatusGlyph'
import { PageLink } from '@/components/PageBase'

export interface HistoryItem {
  key: string
  href: string
  title: string
  badge: ReactNode
  at: string
  /** The planned time, for maintenance. */
  when?: string
  update: {
    label: string
    time: string
    message: string | null
    tone: string
    kind: GlyphKind
  }
  previous: number
}

function dayLabel(iso: string, timezone: string): string {
  return new Date(iso).toLocaleDateString('en-US', { month: 'short', day: '2-digit', year: 'numeric', timeZone: timezone })
}

function countLabel(count: number, one: string, many: string): string {
  if (count === 1) {
    return '1 ' + one
  }
  return count + ' ' + many
}

function previousLabel(count: number): string {
  if (count === 1) {
    return '1 previous update'
  }
  return count + ' previous updates'
}

export default function HistoryMonth({
  label,
  items,
  timezone,
  emptyText,
  one,
  many,
}: {
  label: string
  items: HistoryItem[]
  timezone: string
  emptyText: string
  one: string
  many: string
}) {
  return (
    <section className="history-month">
      <header className="history-month-title">{label}</header>
      {items.length === 0 && (
        <div className="history-empty">
          <Check size={18} /> <span>{emptyText}</span>
        </div>
      )}
      {items.map(function (item) {
        let cardClass = 'history-update-card'
        if (item.previous > 0) {
          cardClass = 'history-update-card stacked'
        }
        return (
          <div className="history-day" key={item.key}>
            <div className="history-day-band">
              <span>{dayLabel(item.at, timezone)}</span>
              <span>{countLabel(1, one, many)}</span>
            </div>
            <PageLink href={item.href} className="history-event">
              <span className="history-event-head">
                <strong>{item.title}</strong>
                {item.badge}
              </span>
              {item.when && (
                <span className="history-event-when">
                  <Calendar /> {item.when}
                </span>
              )}
              <span className="history-timeline">
                <span className="history-update">
                  <span className={'history-marker tone-' + item.update.tone}>
                    <StatusGlyph kind={item.update.kind} size={20} />
                  </span>
                  <span className={cardClass}>
                    <span className="history-update-line">
                      <strong>{item.update.label}</strong>
                      <time>{item.update.time}</time>
                    </span>
                    {item.update.message && <span className="history-update-message">{item.update.message}</span>}
                  </span>
                </span>
                {item.previous > 0 && (
                  <span className="history-previous">
                    <span className="history-marker">
                      <StatusGlyph kind="pending" size={20} />
                    </span>
                    {previousLabel(item.previous)}
                  </span>
                )}
              </span>
            </PageLink>
          </div>
        )
      })}
    </section>
  )
}
