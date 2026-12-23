import { formatBytes } from '@/lib/system'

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
