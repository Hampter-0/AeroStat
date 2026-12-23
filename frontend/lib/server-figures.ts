import { formatBytes } from '@/lib/system'
import type { DayHistory, ServerSummary } from '@/lib/types'

export interface Space {
  name: string
  used: number
  total: number
  percent: number
}

export interface Figures {
  host: string | null
  system: string | null
  /** Unix time in seconds. */
  booted_at: number | null
  cores: number | null
  load: number[] | null
  cpu: number | null
  memory: Space | null
  /** Bytes per second. */
  received: number | null
  sent: number | null
  disks: Space[]
  drives: { name: string; model: string | null; healthy: boolean | null; temperature: number | null; worn: number | null }[]
  gpus: { name: string; temperature: number | null; busy: number | null; memory: Space | null }[]
  /** Extra exporters that did not answer. */
  problems: string[]
}

export interface FigurePoint {
  t: string
  value: number
  highest: number
}

export interface FigureSeries {
  metric: string
  target: string
  points: FigurePoint[]
}

export interface ServerFigures {
  range: string
  bucket_seconds: number
  from: string
  to: string
  figures: Figures | null
  read_at: string | null
  warnings: { message: string; started_at: string }[]
  series: FigureSeries[]
}

export function percentLabel(value: number): string {
  return Math.round(value) + '%'
}

export function degreesLabel(value: number): string {
  return Math.round(value) + ' °C'
}

export function speedLabel(value: number): string {
  return formatBytes(value).replace(/\.\d+/, function (digits) {
    return digits.slice(0, 2)
  }) + '/s'
}

/** The figures of a server that visitors see, in a fixed order. */
export function publicFigures(server: ServerSummary): { label: string; value: string }[] {
  const figures: { label: string; value: string }[] = []
  if (typeof server.cpu_percent === 'number') {
    figures.push({ label: 'CPU', value: percentLabel(server.cpu_percent) })
  }
  if (typeof server.memory_percent === 'number') {
    figures.push({ label: 'Memory', value: percentLabel(server.memory_percent) })
  }
  if (typeof server.disk_percent === 'number') {
    figures.push({ label: 'Disk', value: percentLabel(server.disk_percent) })
  }
  if (typeof server.received === 'number' && typeof server.sent === 'number') {
    figures.push({ label: 'Network', value: speedLabel(server.received + server.sent) })
  }
  return figures
}

/** The response time of a server is only that of its exporter, so it is left out next to real figures. */
export function withoutResponseTimes(days: DayHistory[]): DayHistory[] {
  return days.map(function (day) {
    return { ...day, avg_response_time_ms: null }
  })
}
