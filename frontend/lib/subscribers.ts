export interface Subscriber {
  id: number
  email: string
  groups: string[] | null
  /** The extra status page, or null for the main one. */
  page: string | null
  confirmed_at: string | null
  created_at: string
}

export const SUBSCRIBER_EVENTS = [
  'service_down',
  'service_up',
  'incident_created',
  'incident_updated',
  'incident_resolved',
  'maintenance_scheduled',
  'maintenance_started',
  'maintenance_completed',
  'maintenance_cancelled',
]

export interface SubscriberList {
  enabled: boolean
  events: string[]
  mail_ready: boolean
  url_ready: boolean
  subscribers: Subscriber[]
  total: number
  confirmed: number
  has_pages: boolean
  page: number
  per_page: number
}

export interface SubscriberQuery {
  q: string
  perPage: number
  page: number
}

export const SUBSCRIBER_PER_PAGE_OPTIONS = [10, 25, 50, 100]
export const SUBSCRIBER_DEFAULT_PER_PAGE = 25

export function subscribersHref(query: SubscriberQuery): string {
  const params = new URLSearchParams()
  if (query.q) {
    params.set('q', query.q)
  }
  if (query.perPage !== SUBSCRIBER_DEFAULT_PER_PAGE) {
    params.set('per_page', String(query.perPage))
  }
  if (query.page > 1) {
    params.set('page', String(query.page))
  }
  const text = params.toString()
  if (text) {
    return '/manage/subscribers?' + text
  }
  return '/manage/subscribers'
}

export function subscribersApiPath(query: SubscriberQuery): string {
  const params = new URLSearchParams({ page: String(query.page), per_page: String(query.perPage) })
  if (query.q) {
    params.set('q', query.q)
  }
  return '/subscribers?' + params.toString()
}
