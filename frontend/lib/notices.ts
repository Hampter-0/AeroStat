export const NOTICE_KINDS = [
  { id: 'down', label: 'Service disruption', hint: 'When services are down' },
  { id: 'slow', label: 'Degraded performance', hint: 'When services answer slower than their limit' },
  { id: 'stale', label: 'Late checks', hint: 'When checks stopped running, so the status may be out of date' },
  { id: 'incidents', label: 'Ongoing incidents', hint: 'Incidents that are not resolved yet' },
  { id: 'maintenance_now', label: 'Maintenance in progress', hint: 'Maintenance that is running now' },
  { id: 'maintenance_planned', label: 'Planned maintenance', hint: 'Maintenance in the coming days' },
]

export function hiddenFromForm(formData: FormData): string | null {
  const shown: string[] = []
  for (const value of formData.getAll('show_notice')) {
    shown.push(String(value))
  }
  const hidden: string[] = []
  for (const kind of NOTICE_KINDS) {
    if (!shown.includes(kind.id)) {
      hidden.push(kind.id)
    }
  }
  if (hidden.length === 0) {
    return null
  }
  return hidden.join(',')
}
