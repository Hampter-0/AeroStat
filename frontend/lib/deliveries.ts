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
  page: number
}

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
  params.set('page', String(query.page))
  return '/deliveries?' + params.toString()
}
