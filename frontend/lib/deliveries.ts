export interface DeliveryRow {
  id: number
  channel: 'discord' | 'slack' | 'webhook' | 'email'
  kind: string
  title: string
  target: string
  ok: boolean
  error: string | null
  retry_of: number | null
  created_at: string
}

export interface DeliveryList {
  deliveries: DeliveryRow[]
  total: number
  page: number
  per_page: number
  keep_days: number
}

export interface DeliveryDetail extends DeliveryRow {
  payload: Record<string, unknown>
}

export interface DeliveryQuery {
  channel: string
  failed: boolean
  q: string
  page: number
  perPage: number
}

export const DELIVERY_PER_PAGE_OPTIONS = [10, 25, 50, 100]
export const DELIVERY_DEFAULT_PER_PAGE = 25

export const DELIVERY_CHANNELS = [
  { id: '', label: 'All' },
  { id: 'email', label: 'Email' },
  { id: 'discord', label: 'Discord' },
  { id: 'slack', label: 'Slack' },
  { id: 'webhook', label: 'Webhook' },
]

export function channelLabel(channel: string): string {
  for (const option of DELIVERY_CHANNELS) {
    if (option.id === channel) {
      return option.label
    }
  }
  return channel
}

export function deliveriesHref(query: DeliveryQuery): string {
  const params = new URLSearchParams()
  params.set('tab', 'deliveries')
  if (query.channel) {
    params.set('channel', query.channel)
  }
  if (query.failed) {
    params.set('failed', '1')
  }
  if (query.q) {
    params.set('q', query.q)
  }
  if (query.perPage !== DELIVERY_DEFAULT_PER_PAGE) {
    params.set('per_page', String(query.perPage))
  }
  if (query.page > 1) {
    params.set('page', String(query.page))
  }
  return '/manage/system?' + params.toString()
}

export function deliveriesApiPath(query: DeliveryQuery): string {
  const params = new URLSearchParams()
  if (query.channel) {
    params.set('channel', query.channel)
  }
  if (query.failed) {
    params.set('failed', 'true')
  }
  if (query.q) {
    params.set('q', query.q)
  }
  params.set('page', String(query.page))
  params.set('per_page', String(query.perPage))
  return '/deliveries?' + params.toString()
}
