import { cache } from 'react'
import { affectedLabels } from './affected'
import { getStatus } from './api'
import { getPanelStatus, ManageApiError, manageFetch } from './manage'
import type { Incident, IncidentDetail, MaintenanceDetail, MaintenanceWindow, ServiceStatus, UptimeStats } from './types'

/** What the panel shows covers every status page, so it never comes from the public API. */
export async function getPanelIncidents(): Promise<Incident[]> {
  return manageFetch<Incident[]>('/incidents')
}

export async function getPanelMaintenance(): Promise<MaintenanceWindow[]> {
  return manageFetch<MaintenanceWindow[]>('/maintenance')
}

export async function getPanelUptime(serviceId: string): Promise<UptimeStats> {
  return manageFetch<UptimeStats>('/services/' + encodeURIComponent(serviceId) + '/uptime')
}

async function orNull<T>(path: string): Promise<T | null> {
  try {
    return await manageFetch<T>(path)
  } catch (error) {
    if (error instanceof ManageApiError && (error.status === 404 || error.status === 400)) {
      return null
    }
    throw error
  }
}

export const getPanelIncident = cache(async function (id: string): Promise<IncidentDetail | null> {
  return orNull<IncidentDetail>('/incidents/' + encodeURIComponent(id))
})

export const getPanelMaintenanceItem = cache(async function (id: string): Promise<MaintenanceDetail | null> {
  return orNull<MaintenanceDetail>('/maintenance/' + encodeURIComponent(id))
})

/** Names for affected services. Someone who may not see the services gets the names on the main status page. */
export async function getPanelLabeler(): Promise<(affected: string[] | null) => string[]> {
  let services: ServiceStatus[] = []
  try {
    services = await getPanelStatus()
  } catch {
    services = await getStatus().catch(function () {
      return []
    })
  }
  return function (affected: string[] | null) {
    if (!affected || affected.length === 0) {
      return []
    }
    return affectedLabels(affected, services)
  }
}
