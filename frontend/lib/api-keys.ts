export interface ApiKey {
  id: number
  name: string
  prefix: string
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
