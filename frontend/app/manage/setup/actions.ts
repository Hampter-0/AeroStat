'use server'

import { revalidatePath } from 'next/cache'
import { failed, trimmedText } from '@/lib/form-data'
import { manageFetch } from '@/lib/manage'
import { setSessionCookie } from '@/lib/session-cookie'
import type { NotificationSettings } from '@/lib/notifications'

export interface StepResult {
  error: string | null
  success: string | null
}

export async function checkSetupCode(code: string): Promise<StepResult> {
  try {
    await manageFetch('/setup/check', { method: 'POST', body: JSON.stringify({ code: code }) })
  } catch (error) {
    return failed(error)
  }
  return { error: null, success: null }
}

export async function createOwner(formData: FormData): Promise<StepResult> {
  const password = String(formData.get('password') || '')
  if (password !== String(formData.get('confirm') || '')) {
    return { error: 'The passwords are not the same', success: null }
  }
  let reply: { token: string; expires_at: string }
  try {
    reply = await manageFetch<{ token: string; expires_at: string }>('/setup', {
      method: 'POST',
      body: JSON.stringify({
        code: trimmedText(formData, 'code'),
        username: trimmedText(formData, 'username'),
        email: trimmedText(formData, 'email'),
        password: password,
      }),
    })
  } catch (error) {
    return failed(error)
  }
  await setSessionCookie(reply.token, reply.expires_at)
  return { error: null, success: 'Your account is ready' }
}

export async function saveSite(formData: FormData): Promise<StepResult> {
  const body: Record<string, string | null> = {}
  for (const key of ['site_name', 'public_url', 'timezone', 'theme']) {
    const value = trimmedText(formData, key)
    if (value === '') {
      body[key] = null
    } else {
      body[key] = value
    }
  }
  try {
    await manageFetch('/settings', { method: 'PATCH', body: JSON.stringify(body) })
    const logo = formData.get('logo')
    if (logo instanceof File && logo.size > 0) {
      await manageFetch('/brand/logo', {
        method: 'PUT',
        headers: { 'content-type': logo.type },
        body: Buffer.from(await logo.arrayBuffer()),
      })
    }
  } catch (error) {
    return failed(error)
  }
  revalidatePath('/', 'layout')
  return { error: null, success: 'Saved' }
}

export async function saveEmail(formData: FormData): Promise<StepResult> {
  const to = trimmedText(formData, 'to')
  try {
    await manageFetch('/email/settings', {
      method: 'PUT',
      body: JSON.stringify({
        disabled: false,
        host: trimmedText(formData, 'host'),
        port: trimmedText(formData, 'port'),
        encryption: trimmedText(formData, 'encryption'),
        username: trimmedText(formData, 'username'),
        password: String(formData.get('password') || ''),
        from_address: trimmedText(formData, 'from_address'),
        from_name: '',
      }),
    })
    if (to !== '') {
      await manageFetch('/email/test', { method: 'POST', body: JSON.stringify({ to: to }) })
    }
  } catch (error) {
    return failed(error)
  }
  if (to === '') {
    return { error: null, success: 'Saved' }
  }
  return { error: null, success: 'Saved. A test email is on its way to ' + to + '.' }
}

export async function saveWebhooks(formData: FormData): Promise<StepResult> {
  const discord = trimmedText(formData, 'discord_webhook_url')
  const slack = trimmedText(formData, 'slack_webhook_url')
  if (discord === '' && slack === '') {
    return { error: 'Paste a Discord or Slack webhook URL, or skip this step', success: null }
  }
  let sent: string[] = []
  try {
    const current = await manageFetch<NotificationSettings>('/notifications')
    const body: Record<string, string | string[]> = { events: current.events }
    if (discord !== '') {
      body.discord_webhook_url = discord
    }
    if (slack !== '') {
      body.slack_webhook_url = slack
    }
    await manageFetch('/notifications', { method: 'PUT', body: JSON.stringify(body) })
    const result = await manageFetch<{ sent: string[] }>('/notifications/test', { method: 'POST' })
    sent = result.sent
  } catch (error) {
    return failed(error)
  }
  return { error: null, success: 'Saved. A test message went to ' + sent.join(' and ') + '.' }
}

export async function addFirstService(formData: FormData): Promise<StepResult> {
  try {
    await manageFetch('/services', {
      method: 'POST',
      body: JSON.stringify({
        name: trimmedText(formData, 'name'),
        check_type: 'http',
        url: trimmedText(formData, 'url'),
        expected_status: [200],
        check_interval_seconds: 60,
      }),
    })
  } catch (error) {
    return failed(error)
  }
  revalidatePath('/', 'layout')
  return { error: null, success: 'Added. The first check runs in a few seconds.' }
}
