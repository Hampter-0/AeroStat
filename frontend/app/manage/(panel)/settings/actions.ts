'use server'

import { revalidatePath } from 'next/cache'
import type { FormState } from '@/app/manage/actions'
import { errorMessage, manageFetch } from '@/lib/manage'
import { hiddenFromForm } from '@/lib/notices'
import type { CodeTheme } from '@/lib/code-themes'

const KEYS = ['site_name', 'site_description', 'contact_url', 'company_name', 'company_url', 'public_url', 'primary_color', 'timezone', 'metrics_retention_days', 'activity_retention_days', 'delivery_retention_days', 'details_retention_days', 'down_after_checks', 'slow_checks', 'slow_window', 'backup_schedule', 'backup_keep', 'backup_before_update', 'hidden_notices', 'theme', 'theme_colors', 'hide_powered_by', 'replace_header', 'block_private_checks', 'trusted_proxies', 'analytics_provider', 'analytics_id', 'analytics_url']
const ASSETS = ['logo', 'favicon']

function refreshEverything() {
  revalidatePath('/', 'layout')
}

export async function saveSettings(_state: FormState, formData: FormData): Promise<FormState> {
  const body: Record<string, string | null> = {}
  for (const key of KEYS) {
    if (formData.has(key)) {
      const value = String(formData.get(key) || '').trim()
      if (value === '') {
        body[key] = null
      } else {
        body[key] = value
      }
    }
  }
  if (formData.has('notices_form')) {
    body.hidden_notices = hiddenFromForm(formData)
  }
  if (formData.has('monitoring_form') && !formData.has('block_private_checks')) {
    body.block_private_checks = null
  }
  if (formData.has('footer_form') && !formData.has('hide_powered_by')) {
    body.hide_powered_by = null
  }
  if (formData.has('header_form') && !formData.has('replace_header')) {
    body.replace_header = null
  }

  try {
    await manageFetch('/settings', { method: 'PATCH', body: JSON.stringify(body) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  return { error: null, success: 'Saved' }
}

export async function resetSetting(_state: FormState, formData: FormData): Promise<FormState> {
  const key = String(formData.get('key') || '')
  if (!KEYS.includes(key)) {
    return { error: 'Unknown setting', success: null }
  }
  try {
    await manageFetch('/settings', { method: 'PATCH', body: JSON.stringify({ [key]: null }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  return { error: null, success: 'Reset to default' }
}

export async function uploadAsset(_state: FormState, formData: FormData): Promise<FormState> {
  const name = String(formData.get('name') || '')
  const file = formData.get('file')
  if (!ASSETS.includes(name)) {
    return { error: 'Unknown file', success: null }
  }
  if (!(file instanceof File) || file.size === 0) {
    return { error: 'Choose a file first', success: null }
  }

  let contentType = file.type
  if (!contentType && file.name.toLowerCase().endsWith('.ico')) {
    contentType = 'image/x-icon'
  }

  try {
    await manageFetch('/brand/' + name, {
      method: 'PUT',
      headers: { 'content-type': contentType },
      body: Buffer.from(await file.arrayBuffer()),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  return { error: null, success: 'Uploaded' }
}

export async function removeAsset(_state: FormState, formData: FormData): Promise<FormState> {
  const name = String(formData.get('name') || '')
  if (!ASSETS.includes(name)) {
    return { error: 'Unknown file', success: null }
  }
  try {
    await manageFetch('/brand/' + name, { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  return { error: null, success: 'Removed' }
}

interface CheckResult {
  current: string
  latest: string | null
  update_available: boolean
  check_error: string | null
}

export async function checkForUpdates(): Promise<FormState> {
  let result: CheckResult
  try {
    result = await manageFetch<CheckResult>('/version/check', { method: 'POST' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage', 'layout')
  if (result.check_error) {
    return { error: result.check_error, success: null }
  }
  if (result.update_available && result.latest) {
    return { error: null, success: 'Checked just now: v' + result.latest + ' is available' }
  }
  return { error: null, success: 'Checked just now: you are on the latest version' }
}

export async function saveNotifications(_state: FormState, formData: FormData): Promise<FormState> {
  const events: string[] = []
  for (const value of formData.getAll('events')) {
    events.push(String(value))
  }
  const body: Record<string, string | string[]> = {
    events: events,
  }
  for (const field of ['discord_webhook_url', 'slack_webhook_url', 'webhook_url', 'webhook_secret']) {
    const value = String(formData.get(field) || '').trim()
    if (formData.get('remove_' + field) === 'on') {
      body[field] = ''
    } else if (value) {
      body[field] = value
    }
  }

  try {
    await manageFetch('/notifications', { method: 'PUT', body: JSON.stringify(body) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  return { error: null, success: 'Saved' }
}

export async function sendTestEmail(_state: FormState, formData: FormData): Promise<FormState> {
  const to = String(formData.get('to') || '').trim()
  try {
    await manageFetch('/email/test', { method: 'POST', body: JSON.stringify({ to: to }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  return { error: null, success: 'Sent to ' + to + '. It can take a minute to arrive.' }
}

export async function sendTestNotification(): Promise<FormState> {
  let sent: string[] = []
  try {
    const result = await manageFetch<{ sent: string[] }>('/notifications/test', { method: 'POST' })
    sent = result.sent
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  return { error: null, success: 'Sent to ' + sent.join(', ') + '.' }
}

interface TemplateResult {
  error: string | null
  title: string
  body: string
  emailSubject: string
  emailHtml: string
}

interface PreviewResponse {
  title: string
  body: string
  email_subject: string | null
  email_html: string | null
}

export async function previewTemplate(id: string, title: string, body: string, emailSubject: string, emailBody: string): Promise<TemplateResult> {
  try {
    const result = await manageFetch<PreviewResponse>('/notifications/templates/preview', {
      method: 'POST',
      body: JSON.stringify({ id: id, title: title, body: body, email_subject: emailSubject, email_body: emailBody }),
    })
    return { error: null, title: result.title, body: result.body, emailSubject: result.email_subject || '', emailHtml: result.email_html || '' }
  } catch (error) {
    return { error: errorMessage(error), title: '', body: '', emailSubject: '', emailHtml: '' }
  }
}

export async function saveTemplate(
  id: string,
  title: string,
  body: string,
  emailSubject: string,
  emailBody: string,
  enabled: boolean,
): Promise<FormState> {
  try {
    await manageFetch('/notifications/templates', {
      method: 'PUT',
      body: JSON.stringify({ id: id, title: title, body: body, email_subject: emailSubject, email_body: emailBody, enabled: enabled }),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  return { error: null, success: 'Saved' }
}

export async function testTemplate(id: string, title: string, body: string, emailSubject: string, emailBody: string): Promise<FormState> {
  let sent: string[] = []
  try {
    const result = await manageFetch<{ sent: string[] }>('/notifications/templates/test', {
      method: 'POST',
      body: JSON.stringify({ id: id, title: title, body: body, email_subject: emailSubject, email_body: emailBody }),
    })
    sent = result.sent
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  return { error: null, success: 'Test sent to ' + sent.join(', ') + '.' }
}

interface CodeThemeResult {
  error: string | null
  theme: CodeTheme | null
}

export async function saveCodeTheme(theme: CodeTheme): Promise<CodeThemeResult> {
  const body = JSON.stringify({
    name: theme.name,
    target: theme.target,
    css: theme.css,
    header_html: theme.header_html,
    footer_html: theme.footer_html,
    js: theme.js,
  })
  let saved: CodeTheme
  try {
    if (theme.id) {
      saved = await manageFetch<CodeTheme>('/code-themes/' + theme.id, { method: 'PUT', body: body })
    } else {
      saved = await manageFetch<CodeTheme>('/code-themes', { method: 'POST', body: body })
    }
  } catch (error) {
    return { error: errorMessage(error), theme: null }
  }
  refreshEverything()
  return { error: null, theme: saved }
}

export async function toggleCodeTheme(id: number, enabled: boolean): Promise<FormState> {
  try {
    await manageFetch('/code-themes/' + id + '/enabled', { method: 'PUT', body: JSON.stringify({ enabled: enabled }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  return { error: null, success: null }
}

export async function deleteCodeTheme(id: number): Promise<FormState> {
  try {
    await manageFetch('/code-themes/' + id, { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  return { error: null, success: null }
}

export async function importCodeTheme(formData: FormData): Promise<CodeThemeResult> {
  const file = formData.get('file')
  if (!(file instanceof File) || file.size === 0) {
    return { error: 'Choose a zip file first', theme: null }
  }
  let theme: CodeTheme
  try {
    theme = await manageFetch<CodeTheme>('/code-themes/import', {
      method: 'POST',
      headers: { 'content-type': 'application/zip' },
      body: Buffer.from(await file.arrayBuffer()),
    })
  } catch (error) {
    return { error: errorMessage(error), theme: null }
  }
  refreshEverything()
  return { error: null, theme: theme }
}

export async function toggleChannel(channel: string, enabled: boolean): Promise<FormState> {
  try {
    await manageFetch('/notifications/channels/' + channel, { method: 'PUT', body: JSON.stringify({ enabled: enabled }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  let success = 'Turned off'
  if (enabled) {
    success = 'Turned on'
  }
  return { error: null, success: success }
}

export async function newCalendar(): Promise<FormState> {
  try {
    await manageFetch('/notifications/calendar', { method: 'POST' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  return { error: null, success: 'Calendar address ready' }
}

export async function setCalendarHidden(hidden: boolean): Promise<FormState> {
  try {
    await manageFetch('/notifications/calendar/options', { method: 'PUT', body: JSON.stringify({ hidden_services: hidden }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  let success = 'Hidden services are left out'
  if (hidden) {
    success = 'Hidden services are in the calendar'
  }
  return { error: null, success: success }
}

export async function removeCalendar(): Promise<FormState> {
  try {
    await manageFetch('/notifications/calendar', { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  return { error: null, success: 'Turned off. The address stopped working.' }
}

export async function savePushChannel(kind: string, _state: FormState, formData: FormData): Promise<FormState> {
  const values: Record<string, string> = {}
  for (const [key, value] of formData.entries()) {
    if (typeof value === 'string' && !key.startsWith('$')) {
      values[key] = value
    }
  }
  try {
    await manageFetch('/notifications/push/' + kind, { method: 'PUT', body: JSON.stringify({ values: values }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  return { error: null, success: 'Saved' }
}

export async function removePushChannel(kind: string): Promise<FormState> {
  try {
    await manageFetch('/notifications/push/' + kind, { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/settings')
  return { error: null, success: 'Removed' }
}

export async function testPushChannel(kind: string): Promise<FormState> {
  let sent: string[] = []
  try {
    const result = await manageFetch<{ sent: string[] }>('/notifications/push/' + kind + '/test', { method: 'POST' })
    sent = result.sent
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  return { error: null, success: 'Sent to ' + sent.join(', ') + '.' }
}

export async function savePrivatePage(_state: FormState, formData: FormData): Promise<FormState> {
  const enabled = formData.get('private_page') === 'true'
  const password = String(formData.get('page_password') || '')
  try {
    await manageFetch('/settings/private-page', { method: 'PUT', body: JSON.stringify({ enabled: enabled, password: password }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  refreshEverything()
  let message = 'The status page is public'
  if (enabled) {
    message = 'The status page is private'
  }
  return { error: null, success: message }
}

export async function startUpdate(): Promise<FormState> {
  try {
    await manageFetch('/system/update', { method: 'POST' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/system')
  return { error: null, success: 'Update started. AeroStat restarts in a minute or two.' }
}
