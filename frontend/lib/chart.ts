const HOUR_MS = 60 * 60 * 1000

export interface Tick {
  time: number
  label: string
}

/** The top of an axis with three lines, just above `value`. */
export function niceMax(value: number): number {
  if (value <= 0) {
    return 100
  }
  const raw = (value * 1.1) / 3
  const power = Math.pow(10, Math.floor(Math.log10(raw)))
  for (const step of [1, 1.5, 2, 2.5, 3, 4, 5, 6, 8, 10]) {
    if (step * power >= raw) {
      return step * power * 3
    }
  }
  return 30 * power
}

function localParts(time: number, timezone: string): { hour: number; day: number } {
  const parts = new Intl.DateTimeFormat('en-GB', { hour: 'numeric', day: 'numeric', hourCycle: 'h23', timeZone: timezone }).formatToParts(new Date(time))
  let hour = 0
  let day = 1
  for (const part of parts) {
    if (part.type === 'hour') {
      hour = Number(part.value)
    } else if (part.type === 'day') {
      day = Number(part.value)
    }
  }
  return { hour: hour, day: day }
}

function dayLabel(time: number, timezone: string): string {
  return new Date(time).toLocaleDateString('en-GB', { day: 'numeric', month: 'short', timeZone: timezone })
}

function hourLabel(time: number, timezone: string): string {
  return new Date(time).toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', hour12: false, timeZone: timezone })
}

function monthTicks(from: number, to: number, timezone: string): Tick[] {
  let noon = Math.ceil(from / HOUR_MS) * HOUR_MS
  while (localParts(noon, timezone).hour !== 12 && noon < from + 25 * HOUR_MS) {
    noon = noon + HOUR_MS
  }
  const ticks: Tick[] = []
  while (noon <= to) {
    if (localParts(noon, timezone).day === 1) {
      const time = noon - 12 * HOUR_MS
      if (time >= from) {
        ticks.push({ time: time, label: new Date(noon).toLocaleDateString('en-GB', { month: 'short', timeZone: timezone }) })
      }
    }
    noon = noon + 24 * HOUR_MS
  }
  return ticks
}

/** The times under a chart, on whole hours or days in the page's time zone. */
export function timeTicks(from: number, to: number, timezone: string): Tick[] {
  const span = to - from
  if (span > 60 * 24 * HOUR_MS) {
    return monthTicks(from, to, timezone)
  }
  if (span <= 3 * HOUR_MS) {
    let minuteStep = 30
    if (span <= 1.5 * HOUR_MS) {
      minuteStep = 15
    }
    const stepMs = minuteStep * 60 * 1000
    const short: Tick[] = []
    let moment = Math.ceil(from / stepMs) * stepMs
    while (moment <= to) {
      short.push({ time: moment, label: hourLabel(moment, timezone) })
      moment = moment + stepMs
    }
    return short
  }

  let hourStep = 3
  if (span > 2 * 24 * HOUR_MS) {
    hourStep = 24
  }
  if (span > 10 * 24 * HOUR_MS) {
    hourStep = 48
  }
  if (span <= 8 * HOUR_MS) {
    hourStep = 1
  }

  const ticks: Tick[] = []
  let midnights = 0
  let time = Math.ceil(from / HOUR_MS) * HOUR_MS
  while (time <= to) {
    const local = localParts(time, timezone)
    if (hourStep >= 24) {
      if (local.hour === 0) {
        if (hourStep === 24 || midnights % 2 === 0) {
          ticks.push({ time: time, label: dayLabel(time, timezone) })
        }
        midnights = midnights + 1
      }
    } else if (local.hour % hourStep === 0) {
      let label = hourLabel(time, timezone)
      if (local.hour === 0) {
        label = dayLabel(time, timezone)
      }
      ticks.push({ time: time, label: label })
    }
    time = time + HOUR_MS
  }
  return ticks
}

export function formatPoint(iso: string, timezone: string, daily?: boolean): string {
  const date = new Date(iso)
  if (daily) {
    return date.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })
  }
  const day = date.toLocaleDateString('en-GB', { weekday: 'short', day: 'numeric', month: 'short', timeZone: timezone })
  const time = date.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit', hour12: false, timeZone: timezone })
  return day + ', ' + time
}
