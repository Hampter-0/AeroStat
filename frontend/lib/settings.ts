export interface ManageSettings {
  values: Record<string, string | null>
  defaults: {
    timezone: string
    metrics_retention_days: number
    activity_retention_days: number
    delivery_retention_days: number
    details_retention_days: number
    down_after_checks: number
    slow_checks: number
    slow_window: number
  }
  logo_version: number | null
  favicon_version: number | null
}

export function value(settings: ManageSettings, key: string): string {
  const stored = settings.values[key]
  if (stored) {
    return stored
  }
  return ''
}

export function savedThemeColors(settings: ManageSettings): unknown {
  const stored = settings.values['theme_colors']
  if (!stored) {
    return {}
  }
  try {
    return JSON.parse(stored)
  } catch {
    return {}
  }
}
