export interface ServiceStatus {
  id: string
  name: string
  group_id: string | null
  group_name: string | null
  status: 'online' | 'offline' | null
  paused: boolean
  response_time_ms: number | null
  checked_at: string | null
  stale: boolean
  slow_ms: number | null
  slow_limit_ms: number | null
  description: string | null
  link: string | null
  group_open: boolean | null
  /** Only for a server that shows figures to visitors. */
  server?: ServerSummary
  hidden?: boolean
}

/** A figure that was not chosen is missing, one that is not known right now is null. */
export interface ServerSummary {
  cpu_percent?: number | null
  memory_percent?: number | null
  /** The fullest disk. */
  disk_percent?: number | null
  /** Bytes per second. */
  received?: number | null
  sent?: number | null
}

export interface MaintenanceWindow {
  id: number
  title: string
  description: string | null
  status: string
  affected_services: string[] | null
  scheduled_start: string
  scheduled_end: string
  created_at: string
  repeat_kind?: string | null
  repeat_cron?: string | null
  repeat_timezone?: string | null
  latest_update?: LatestUpdate | null
  previous_updates?: number
}

export interface UptimeStats {
  service_id: string
  uptime_percent: number
  avg_response_time_ms: number
  total_checks: number
  period_days: number
  days: DayHistory[]
}

export interface DayEvent {
  kind: 'incident' | 'maintenance'
  id: number
  title: string
}

export interface DayHistory {
  date: string
  status: 'online' | 'degraded' | 'offline' | 'maintenance' | 'no_data'
  downtime_minutes: number
  uptime_percent?: number | null
  avg_response_time_ms?: number | null
  slow_minutes?: number
  events: DayEvent[]
}

export interface MonthHistory {
  year: number
  month: number
  uptime_percent: number | null
  days: DayHistory[]
}

export interface UptimeHistory {
  service_id: string
  months: MonthHistory[]
  has_older: boolean
}

export interface ResponsePoint {
  t: string
  ms: number
}

export interface ResponseTimes {
  range: string
  bucket_seconds: number
  from: string
  to: string
  points: ResponsePoint[]
}

export interface Incident {
  id: number
  title: string
  description: string | null
  status: string
  severity: string
  affected_services: string[] | null
  created_at: string
  resolved_at: string | null
  latest_update?: LatestUpdate | null
  previous_updates?: number
}

export interface LatestUpdate {
  status: string
  message: string
  created_at: string
}

export interface StatusUpdate {
  id: number
  status: string
  message: string
  created_at: string
  services?: string[]
}

export interface IncidentDetail extends Incident {
  updates: StatusUpdate[]
}

export interface MaintenanceDetail extends MaintenanceWindow {
  updates: StatusUpdate[]
}
