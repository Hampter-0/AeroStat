export interface ApiKey {
  id: number
  name: string
  prefix: string
  scopes: string[]
  expires_at: string | null
  last_used_at: string | null
  created_by: string | null
  created_at: string
}

export const KEY_LIFETIMES = [
  { value: '30', label: '30 days' },
  { value: '90', label: '90 days' },
  { value: '365', label: '1 year' },
  { value: '', label: 'Never' },
]

/** What a key may read. The value matches the backend scope. */
export const KEY_SCOPES = [
  { value: 'metrics', label: 'Metrics', hint: 'Read /metrics, for Prometheus and Grafana.' },
  { value: 'status', label: 'Status API', hint: 'Read the status API while the status page is private.' },
]

/** The labels of a key's scopes, joined for a table cell. */
export function scopeLabels(scopes: string[]): string {
  return KEY_SCOPES.filter(function (scope) {
    return scopes.includes(scope.value)
  })
    .map(function (scope) {
      return scope.label
    })
    .join(', ')
}
