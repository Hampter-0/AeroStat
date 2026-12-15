export interface CheckLogEntry {
  id: number
  service_id: string
  service_name: string
  status: string
  response_time: number
  status_code: number | null
  error: string | null
  details: string | null
  checked_at: string
}

export interface CheckLog {
  entries: CheckLogEntry[]
  total: number
  more: boolean
  page: number
  per_page: number
  services: { id: string; name: string }[]
  keep_days: number
}

export interface CheckLogQuery {
  service: string
  status: string
  from: string
  to: string
  q: string
  page: number
  perPage: number
}

export const CHECK_LOG_PER_PAGE_OPTIONS = [10, 25, 50, 100]
export const CHECK_LOG_DEFAULT_PER_PAGE = 25

export const CHECK_LOG_STATUSES = [
  { id: '', label: 'All' },
  { id: 'down', label: 'Down' },
  { id: 'up', label: 'Up' },
]

const DAY = /^\d{4}-\d{2}-\d{2}$/

export function readCheckLogQuery(params: { service?: string; status?: string; from?: string; to?: string; q?: string; page?: string; per_page?: string }): CheckLogQuery {
  let perPage = CHECK_LOG_DEFAULT_PER_PAGE
  if (CHECK_LOG_PER_PAGE_OPTIONS.includes(Number(params.per_page))) {
    perPage = Number(params.per_page)
  }
  let status = ''
  if (params.status === 'up' || params.status === 'down') {
    status = params.status
  }
  let from = ''
  if (params.from && DAY.test(params.from)) {
    from = params.from
  }
  let to = ''
  if (params.to && DAY.test(params.to)) {
    to = params.to
  }
  let q = ''
  if (params.q) {
    q = params.q.trim().slice(0, 100)
  }
  return {
    service: (params.service || '').slice(0, 100),
    status: status,
    from: from,
    to: to,
    q: q,
    page: Math.max(1, Number(params.page) || 1),
    perPage: perPage,
  }
}

function filterParams(query: CheckLogQuery): URLSearchParams {
  const params = new URLSearchParams()
  if (query.service) {
    params.set('service', query.service)
  }
  if (query.status) {
    params.set('status', query.status)
  }
  if (query.from) {
    params.set('from', query.from)
  }
  if (query.to) {
    params.set('to', query.to)
  }
  if (query.q) {
    params.set('q', query.q)
  }
  return params
}

export function checkLogHref(query: CheckLogQuery): string {
  const params = filterParams(query)
  params.set('tab', 'checks')
  if (query.perPage !== CHECK_LOG_DEFAULT_PER_PAGE) {
    params.set('per_page', String(query.perPage))
  }
  if (query.page > 1) {
    params.set('page', String(query.page))
  }
  return '/manage/system?' + params.toString()
}

export function checkLogApiPath(query: CheckLogQuery): string {
  const params = filterParams(query)
  params.set('page', String(query.page))
  params.set('per_page', String(query.perPage))
  return '/checks?' + params.toString()
}
