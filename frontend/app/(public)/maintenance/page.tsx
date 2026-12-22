import RetryButton from '@/components/status/RetryButton'
import { maintenanceGlyph } from '@/components/status/EventMarker'
import HistoryMonth, { type HistoryItem } from '@/components/status/HistoryMonth'
import RangePicker from '@/components/status/RangePicker'
import { getAllMaintenance } from '@/lib/api'
import { getDisplayTime } from '@/lib/visitor-time'
import { currentMonth, isInMonth, monthStartIso, pageHref, rangeLabel, readPage, shiftMonth, type CalendarMonth } from '@/lib/months'
import { formatDateTimeLong, formatWindow } from '@/lib/time'
import type { MaintenanceWindow } from '@/lib/types'
import { maintenanceTone } from '@/lib/maintenance'
import StateBadge from '@/components/StateBadge'
import { formatStatus } from '@/lib/format'

function historyItem(maintenanceWindow: MaintenanceWindow, timezone: string): HistoryItem {
  let changedAt = maintenanceWindow.scheduled_start
  if (maintenanceWindow.status === 'completed') {
    changedAt = maintenanceWindow.scheduled_end
  }
  let update = {
    label: formatStatus(maintenanceWindow.status),
    time: formatDateTimeLong(changedAt, timezone),
    message: maintenanceWindow.description,
    tone: maintenanceTone(maintenanceWindow.status),
    kind: maintenanceGlyph(maintenanceWindow.status),
  }
  const latest = maintenanceWindow.latest_update
  let previous = 0
  if (maintenanceWindow.previous_updates) {
    previous = maintenanceWindow.previous_updates
  }
  // Right after a start or end the entry for it can still be on its way. The
  // card then follows the schedule, so the icon always matches the badge.
  if (latest && latest.status !== maintenanceWindow.status) {
    previous = previous + 1
  } else if (latest) {
    update = {
      label: formatStatus(latest.status),
      time: 'Posted ' + formatDateTimeLong(latest.created_at, timezone),
      message: latest.message,
      tone: maintenanceTone(latest.status),
      kind: maintenanceGlyph(latest.status),
    }
  }
  return {
    key: 'maintenance-' + maintenanceWindow.id,
    href: '/maintenance/' + maintenanceWindow.id,
    title: maintenanceWindow.title,
    badge: <StateBadge tone={maintenanceTone(maintenanceWindow.status)}>{formatStatus(maintenanceWindow.status)}</StateBadge>,
    at: maintenanceWindow.scheduled_start,
    when: formatWindow(maintenanceWindow.scheduled_start, maintenanceWindow.scheduled_end, timezone),
    update: update,
    previous: previous,
  }
}

export default async function MaintenancePage({ searchParams }: { searchParams: Promise<{ page?: string }> }) {
  const { timezone } = await getDisplayTime()
  const page = readPage((await searchParams).page)
  let maintenanceWindows: MaintenanceWindow[] = []
  let backendIsDown = false

  try {
    maintenanceWindows = await getAllMaintenance()
  } catch {
    backendIsDown = true
  }

  if (backendIsDown) {
    return (
      <section className="status-unavailable">
        <h2>Status temporarily unavailable</h2>
        <p>We can&apos;t load maintenance history right now. Please check back in a moment.</p>
        <RetryButton />
      </section>
    )
  }

  const now = currentMonth(timezone)
  const windowMonths: CalendarMonth[] = []
  let offset = -1
  while (offset <= 1) {
    windowMonths.push(shiftMonth(now.year, now.month, page * 3 + offset))
    offset = offset + 1
  }
  const lastMonth = windowMonths[2]
  const windowStart = new Date(monthStartIso(windowMonths[0], timezone)).getTime()
  const windowEnd = new Date(monthStartIso(shiftMonth(lastMonth.year, lastMonth.month, 1), timezone)).getTime()

  let hasEarlier = false
  let hasLater = false
  for (const maintenanceWindow of maintenanceWindows) {
    const start = new Date(maintenanceWindow.scheduled_start).getTime()
    if (start < windowStart) {
      hasEarlier = true
    }
    if (start >= windowEnd) {
      hasLater = true
    }
  }

  let previousHref: string | null = null
  if (hasEarlier) {
    previousHref = pageHref('/maintenance', page - 1)
  }
  let nextHref: string | null = null
  if (hasLater) {
    nextHref = pageHref('/maintenance', page + 1)
  }

  return (
    <>
      <div className="archive-heading">
        <h1>Maintenance</h1>
        <RangePicker label={rangeLabel(windowMonths)} previousHref={previousHref} nextHref={nextHref} />
      </div>

      <div className="archive-list">
        {windowMonths.map(function (month) {
          const monthLabel = month.label

          const monthWindows = maintenanceWindows.filter(function (maintenanceWindow) {
            return isInMonth(maintenanceWindow.scheduled_start, month, timezone)
          })

          const items = monthWindows.map(function (maintenanceWindow) {
            return historyItem(maintenanceWindow, timezone)
          })

          return <HistoryMonth key={monthLabel} label={monthLabel} items={items} timezone={timezone} emptyText="No maintenance scheduled" one="maintenance" many="maintenance" />
        })}
      </div>
    </>
  )
}