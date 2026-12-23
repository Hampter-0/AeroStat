'use server'

import { redirect } from 'next/navigation'
import { revalidatePath } from 'next/cache'
import type { FormState } from '@/app/manage/actions'
import { errorMessage, manageFetch } from '@/lib/manage'
import { INTERVAL_UNITS, type CheckTest } from '@/lib/services'
import type { ServerFigures } from '@/lib/server-figures'
import type { ResponseTimes } from '@/lib/types'
import { flash } from '@/lib/flash'

function text(formData: FormData, key: string): string {
  return String(formData.get(key) || '')
}

function parseStatuses(value: string): number[] | null {
  const statuses: number[] = []
  for (const part of value.split(/[\s,]+/)) {
    if (part === '') {
      continue
    }
    const code = Number(part)
    if (!Number.isInteger(code)) {
      return null
    }
    statuses.push(code)
  }
  return statuses
}

function optionalNumber(formData: FormData, key: string): number | null {
  const value = text(formData, key).trim()
  if (value === '') {
    return null
  }
  return Math.round(Number(value))
}

function numberOr(formData: FormData, key: string, fallback: number): number {
  const value = optionalNumber(formData, key)
  if (value === null) {
    return fallback
  }
  return value
}

function intervalSeconds(formData: FormData): number {
  const amount = Number(text(formData, 'interval_amount'))
  let multiplier = 1
  for (const unit of INTERVAL_UNITS) {
    if (unit.value === text(formData, 'interval_unit')) {
      multiplier = unit.seconds
    }
  }
  return Math.round(amount * multiplier)
}

function serviceBody(formData: FormData) {
  let groupId: string | null = text(formData, 'group_id')
  if (groupId === '') {
    groupId = null
  }
  let checkType = text(formData, 'check_type')
  if (checkType === '') {
    checkType = 'http'
  }
  let statuses: number[] | null = [200]
  if (checkType === 'http') {
    statuses = parseStatuses(text(formData, 'expected_status'))
  }
  let dockerHostId: number | null = null
  const dockerText = text(formData, 'docker_host_id')
  if (checkType === 'docker' && dockerText !== '') {
    dockerHostId = Number(dockerText)
  }
  let slowAbove: number | null = null
  const slowText = text(formData, 'slow_above_ms').trim()
  if (slowText !== '') {
    slowAbove = Math.round(Number(slowText))
  }
  let certDays: number | null = null
  const certText = text(formData, 'cert_warn_days').trim()
  if (certText !== '') {
    certDays = Math.round(Number(certText))
  }
  let method = text(formData, 'http_method')
  if (method === '') {
    method = 'GET'
  }
  let authType = text(formData, 'auth_type')
  if (authType === '') {
    authType = 'none'
  }
  let notifyChannels: string[] | null = null
  if (text(formData, 'notify_mode') === 'some') {
    notifyChannels = formData.getAll('notify_channels').map(String)
  }
  // Left out when the form has no pages to pick, so the backend keeps them.
  let pageIds: number[] | undefined = undefined
  if (formData.get('pages_form') === '1') {
    pageIds = formData.getAll('page_ids').map(Number)
  }
  return {
    name: text(formData, 'name'),
    check_type: checkType,
    url: text(formData, 'url'),
    group_id: groupId,
    expected_status: statuses,
    keyword: text(formData, 'keyword'),
    keyword_absent: text(formData, 'keyword_mode') === 'absent',
    dns_record_type: text(formData, 'dns_record_type'),
    dns_expected: text(formData, 'dns_expected'),
    cert_warn_days: certDays,
    docker_host_id: dockerHostId,
    slow_above_ms: slowAbove,
    check_interval_seconds: intervalSeconds(formData),
    http_method: method,
    http_headers: text(formData, 'http_headers'),
    http_body: text(formData, 'http_body'),
    auth_type: authType,
    auth_username: text(formData, 'auth_username'),
    auth_secret: text(formData, 'auth_secret'),
    ignore_tls: formData.get('ignore_tls') === 'on',
    timeout_seconds: numberOr(formData, 'timeout_seconds', 10),
    max_redirects: numberOr(formData, 'max_redirects', 10),
    upside_down: formData.get('upside_down') === 'on',
    down_after_checks: optionalNumber(formData, 'down_after_checks'),
    retry_interval_seconds: optionalNumber(formData, 'retry_interval_seconds'),
    json_path: text(formData, 'json_path'),
    json_expected: text(formData, 'json_expected'),
    http_proxy: text(formData, 'http_proxy'),
    client_cert: text(formData, 'client_cert'),
    client_key: text(formData, 'client_key'),
    use_tls: formData.get('use_tls') === 'on',
    probe_query: text(formData, 'probe_query'),
    cpu_limit: optionalNumber(formData, 'cpu_limit'),
    memory_limit: optionalNumber(formData, 'memory_limit'),
    disk_limit: optionalNumber(formData, 'disk_limit'),
    temperature_limit: optionalNumber(formData, 'temperature_limit'),
    extra_exporters: text(formData, 'extra_exporters'),
    notify_channels: notifyChannels,
    resend_minutes: optionalNumber(formData, 'resend_minutes'),
    description: text(formData, 'description'),
    public_link: text(formData, 'public_link'),
    show_on_page: formData.get('show_on_page') === 'on',
    page_ids: pageIds,
  }
}

function refreshAll() {
  revalidatePath('/manage/services')
}

export async function createService(_state: FormState, formData: FormData): Promise<FormState> {
  const body = serviceBody(formData)
  if (!body.expected_status) {
    return { error: 'Status codes must be numbers, separated by commas', success: null }
  }
  try {
    await manageFetch('/services', { method: 'POST', body: JSON.stringify(body) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  await flash('Service added')
  redirect('/manage/services')
}

export async function updateService(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  const body = serviceBody(formData)
  if (!body.expected_status) {
    return { error: 'Status codes must be numbers, separated by commas', success: null }
  }
  try {
    await manageFetch('/services/' + encodeURIComponent(id), { method: 'PATCH', body: JSON.stringify(body) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  revalidatePath('/manage/services/' + id)
  return { error: null, success: 'Saved. It will be checked again within a few seconds.' }
}

export async function deleteService(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  try {
    await manageFetch('/services/' + encodeURIComponent(id), { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  await flash('Service deleted')
  redirect('/manage/services')
}

export async function pauseService(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  const paused = text(formData, 'paused') === 'true'
  try {
    await manageFetch('/services/' + encodeURIComponent(id) + '/pause', {
      method: 'POST',
      body: JSON.stringify({ paused: paused }),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  revalidatePath('/manage/services/' + id)
  revalidatePath('/', 'layout')
  if (paused) {
    return { error: null, success: 'Paused. No checks and no alerts until you resume it.' }
  }
  return { error: null, success: 'Resumed. It will be checked within a few seconds.' }
}

export async function testService(id: string): Promise<{ result: CheckTest | null; error: string | null }> {
  try {
    const result = await manageFetch<CheckTest>('/services/' + encodeURIComponent(id) + '/test', { method: 'POST' })
    return { result: result, error: null }
  } catch (error) {
    return { result: null, error: errorMessage(error) }
  }
}

export async function checkAllNow(): Promise<FormState> {
  try {
    await manageFetch('/services/check-now', { method: 'POST' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  return { error: null, success: 'All services will be checked within a few seconds' }
}

export async function createGroup(_state: FormState, formData: FormData): Promise<FormState> {
  try {
    await manageFetch('/groups', { method: 'POST', body: JSON.stringify({ name: text(formData, 'name') }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  return { error: null, success: 'Group added' }
}

export async function renameGroup(_state: FormState, formData: FormData): Promise<FormState> {
  let resend: number | null = null
  const resendText = text(formData, 'resend_minutes')
  if (resendText !== '') {
    resend = Number(resendText)
  }
  try {
    await manageFetch('/groups/' + encodeURIComponent(text(formData, 'id')), {
      method: 'PATCH',
      body: JSON.stringify({
        name: text(formData, 'name'),
        notify_together: formData.get('notify_together') === 'on',
        resend_minutes: resend,
        show_on_page: formData.get('show_on_page') === 'on',
        open_by_default: formData.get('open_by_default') === 'on',
      }),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  return { error: null, success: 'Saved' }
}

export async function deleteGroup(_state: FormState, formData: FormData): Promise<FormState> {
  try {
    await manageFetch('/groups/' + encodeURIComponent(text(formData, 'id')), { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  return { error: null, success: null }
}

export async function cloneService(id: string): Promise<{ id: string | null; error: string | null }> {
  try {
    const created = await manageFetch<{ id: string }>('/services/' + encodeURIComponent(id) + '/clone', { method: 'POST' })
    refreshAll()
    return { id: created.id, error: null }
  } catch (error) {
    return { id: null, error: errorMessage(error) }
  }
}

export async function clearHistory(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  try {
    await manageFetch('/services/' + encodeURIComponent(id) + '/history', { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshAll()
  revalidatePath('/manage/services/' + id)
  revalidatePath('/', 'layout')
  return { error: null, success: 'Check history cleared' }
}

export async function saveServiceOrder(groupId: string | null, ids: string[]): Promise<string | null> {
  try {
    await manageFetch('/services/order', { method: 'PUT', body: JSON.stringify({ group_id: groupId, ids: ids }) })
  } catch (error) {
    return errorMessage(error)
  }
  refreshAll()
  revalidatePath('/', 'layout')
  return null
}

export async function saveGroupOrder(ids: string[]): Promise<string | null> {
  try {
    await manageFetch('/groups/order', { method: 'PUT', body: JSON.stringify({ ids: ids }) })
  } catch (error) {
    return errorMessage(error)
  }
  refreshAll()
  revalidatePath('/', 'layout')
  return null
}

export async function bulkServices(
  ids: string[],
  action: string,
  groupId: string | null,
): Promise<{ done: number; error: string | null }> {
  try {
    const result = await manageFetch<{ done: number }>('/services/bulk', {
      method: 'POST',
      body: JSON.stringify({ ids: ids, action: action, group_id: groupId }),
    })
    refreshAll()
    revalidatePath('/', 'layout')
    return { done: result.done, error: null }
  } catch (error) {
    return { done: 0, error: errorMessage(error) }
  }
}

export async function serviceResponseTimes(id: string, range: string): Promise<ResponseTimes | null> {
  try {
    return await manageFetch<ResponseTimes>('/services/' + encodeURIComponent(id) + '/response-times?range=' + encodeURIComponent(range))
  } catch {
    return null
  }
}

export async function serverFigures(id: string, range: string): Promise<ServerFigures | null> {
  try {
    return await manageFetch<ServerFigures>('/services/' + encodeURIComponent(id) + '/server?range=' + encodeURIComponent(range))
  } catch {
    return null
  }
}

export async function groupResponseTimes(ids: string[], range: string): Promise<ResponseTimes | null> {
  try {
    const params = new URLSearchParams({ ids: ids.join(','), range: range })
    return await manageFetch<ResponseTimes>('/response-times?' + params.toString())
  } catch {
    return null
  }
}
