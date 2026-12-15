import RetryButton from '@/components/status/RetryButton'
import HistoryTabs from '@/components/status/HistoryTabs'
import HistoryMonth, { type HistoryItem } from '@/components/status/HistoryMonth'
import StateBadge from '@/components/StateBadge'
import type { GlyphKind } from '@/components/StatusGlyph'
import { formatStatus } from '@/lib/format'
import { incidentTone } from '@/lib/incidents'
import RangePicker from '@/components/status/RangePicker'
import { getIncidentsBetween, hasIncidentsBefore } from '@/lib/api'
import { getDisplayTime } from '@/lib/visitor-time'
import { currentMonth, isInMonth, monthStartIso, pageHref, rangeLabel, readPage, shiftMonth, type CalendarMonth } from '@/lib/months'
import { formatDateTimeLong } from '@/lib/time'
import type { Incident } from '@/lib/types'

function historyItem(incident: Incident, timezone: string): HistoryItem {
  const open = incidentTone('open', incident.severity)
  let update = {
    label: 'Reported',
    time: formatDateTimeLong(incident.created_at, timezone),
    message: incident.description,
    tone: open,
    kind: 'alert' as GlyphKind,
  }
  if (incident.latest_update) {
    let tone = open
    let kind: GlyphKind = 'alert'
    if (incident.latest_update.status === 'resolved') {
      tone = 'green'
      kind = 'check'
    }
    update = {
      label: formatStatus(incident.latest_update.status),
      time: formatDateTimeLong(incident.latest_update.created_at, timezone),
      message: incident.latest_update.message,
      tone: tone,
      kind: kind,
    }
  }
  let previous = 0
  if (incident.previous_updates) {
    previous = incident.previous_updates
  }
  return {
    key: 'incident-' + incident.id,
    href: '/incidents/' + incident.id,
    title: incident.title,
    badge: <StateBadge tone={incidentTone(incident.status, incident.severity)}>{formatStatus(incident.status)}</StateBadge>,
    at: incident.created_at,
    update: update,
    previous: previous,
  }
}

export default async function IncidentsPage({ searchParams }: { searchParams: Promise<{ page?: string }> }) {
  const { timezone } = await getDisplayTime()
  let page = readPage((await searchParams).page)
  if (page > 0) {
    page = 0
  }

  const now = currentMonth(timezone)
  const windowMonths: CalendarMonth[] = []
  let offset = 2
  while (offset >= 0) {
    windowMonths.push(shiftMonth(now.year, now.month, page * 3 - offset))
    offset = offset - 1
  }
  const lastMonth = windowMonths[2]
  const windowStart = monthStartIso(windowMonths[0], timezone)
  const windowEnd = monthStartIso(shiftMonth(lastMonth.year, lastMonth.month, 1), timezone)

  let incidents: Incident[] = []
  let hasOlder = false
  let backendIsDown = false

  try {
    incidents = await getIncidentsBetween(windowStart, windowEnd)
    hasOlder = await hasIncidentsBefore(windowStart)
  } catch {
    backendIsDown = true
  }

  if (backendIsDown) {
    return (
      <section className="status-unavailable">
        <h2>Status temporarily unavailable</h2>
        <p>We can&apos;t load incident history right now. Please check back in a moment.</p>
        <RetryButton />
      </section>
    )
  }

  const orderedMonths = [windowMonths[2], windowMonths[1], windowMonths[0]]

  let previousHref: string | null = null
  if (hasOlder) {
    previousHref = pageHref('/incidents', page - 1)
  }
  let nextHref: string | null = null
  if (page < 0) {
    nextHref = pageHref('/incidents', page + 1)
  }

  return (
    <>
      <div className="archive-heading">
        <HistoryTabs active="incidents" />
        <h1>Previous incidents</h1>
        <RangePicker label={rangeLabel(windowMonths)} previousHref={previousHref} nextHref={nextHref} />
      </div>

      <div className="archive-list">
        {orderedMonths.map(function (month) {
          const monthLabel = month.label

          const monthIncidents = incidents.filter(function (incident) {
            return isInMonth(incident.created_at, month, timezone)
          })

          const items = monthIncidents.map(function (incident) {
            return historyItem(incident, timezone)
          })

          return <HistoryMonth key={monthLabel} label={monthLabel} items={items} timezone={timezone} emptyText="No incidents reported" one="incident" many="incidents" />
        })}
      </div>
    </>
  )
}