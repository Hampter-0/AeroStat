import { cache } from 'react'
import type { Incident, IncidentDetail, MaintenanceDetail, MaintenanceWindow, ResponseTimes, ServiceStatus, UptimeHistory, UptimeStats } from './types'
import { affectedLabels } from './affected'
import { pageFetch } from './page'

export const getStatus = cache(async function (): Promise<ServiceStatus[]> {
  const res = await pageFetch('/api/status')
  if (!res.ok) {
    throw new Error(`Failed to fetch status: ${res.status}`)
  }
  return res.json()
})

export async function getUptimeHistory(serviceId: string, page: number): Promise<UptimeHistory | null> {
  try {
    const res = await pageFetch(`/api/uptime/${encodeURIComponent(serviceId)}/history?page=${page}`)
    if (!res.ok) {
      return null
    }
    return res.json()
  } catch {
    return null
  }
}

export async function getResponseTimes(range: string, service: string): Promise<ResponseTimes | null> {
  const params = new URLSearchParams({ range: range })
  if (service) {
    params.set('service', service)
  }
  try {
    const res = await pageFetch('/api/response-times?' + params.toString())
    if (!res.ok) {
      return null
    }
    return res.json()
  } catch {
    return null
  }
}

export async function getAffectedLabels(affected: string[] | null): Promise<string[]> {
  if (!affected || affected.length === 0) {
    return []
  }
  try {
    const services = await getStatus()
    return affectedLabels(affected, services)
  } catch {
    return []
  }
}

export async function getUptime(serviceId: string): Promise<UptimeStats> {
  const res = await pageFetch(`/api/uptime/${encodeURIComponent(serviceId)}`)
  if (!res.ok) {
    throw new Error(`Failed to fetch uptime for ${serviceId}: ${res.status}`)
  }
  return res.json()
}

export async function getIncidents(): Promise<Incident[]> {
  const res = await pageFetch('/api/incidents')
  if (!res.ok) {
    throw new Error(`Failed to fetch incidents: ${res.status}`)
  }
  return res.json()
}

export async function getIncidentsBetween(fromIso: string, toIso: string): Promise<Incident[]> {
  const params = new URLSearchParams({ from: fromIso, to: toIso, limit: '500' })
  const res = await pageFetch('/api/incidents?' + params.toString())
  if (!res.ok) {
    throw new Error(`Failed to fetch incidents: ${res.status}`)
  }
  return res.json()
}

export async function hasIncidentsBefore(iso: string): Promise<boolean> {
  const params = new URLSearchParams({ to: iso, limit: '1' })
  const res = await pageFetch('/api/incidents?' + params.toString())
  if (!res.ok) {
    throw new Error(`Failed to fetch incidents: ${res.status}`)
  }
  const rows: Incident[] = await res.json()
  return rows.length > 0
}

export async function getAllMaintenance(): Promise<MaintenanceWindow[]> {
  const res = await pageFetch('/api/maintenance')
  if (!res.ok) {
    throw new Error(`Failed to fetch maintenance: ${res.status}`)
  }
  return res.json()
}
export const getIncident = cache(async function (id: string): Promise<IncidentDetail | null> {
  const res = await pageFetch(`/api/incidents/${encodeURIComponent(id)}`)
  if (res.status === 404 || res.status === 400) {
    return null
  }
  if (!res.ok) {
    throw new Error(`Failed to fetch incident ${id}: ${res.status}`)
  }
  return res.json()
})

export const getMaintenance = cache(async function (id: string): Promise<MaintenanceDetail | null> {
  const res = await pageFetch(`/api/maintenance/${encodeURIComponent(id)}`)
  if (res.status === 404 || res.status === 400) {
    return null
  }
  if (!res.ok) {
    throw new Error(`Failed to fetch maintenance ${id}: ${res.status}`)
  }
  return res.json()
})
