'use server'

import { visitorHeaders } from '@/lib/manage'
import { pageHeaders } from '@/lib/page'

export interface SubscribeChoice {
  id: string
  name: string
}

export interface SubscribeState {
  error: string | null
  sentTo: string | null
}

export interface ConfirmState {
  error: string | null
  email: string | null
  groups: string[] | null
}

export interface UnsubscribeState {
  error: string | null
  done: boolean
}

const UNREACHABLE = 'The status page could not be reached. Try again in a moment.'

async function backend(path: string, init: RequestInit = {}): Promise<Response> {
  const headers = new Headers(init.headers)
  headers.set('content-type', 'application/json')
  const visitor = Object.assign(await pageHeaders(), await visitorHeaders())
  for (const name of Object.keys(visitor)) {
    headers.set(name, visitor[name])
  }
  return fetch(process.env.API_URL + path, { ...init, headers, cache: 'no-store' })
}

async function errorText(res: Response): Promise<string> {
  try {
    const body = await res.json()
    if (body && typeof body.error === 'string') {
      return body.error
    }
  } catch {
    return UNREACHABLE
  }
  return UNREACHABLE
}

export async function loadSubscribeChoices(): Promise<SubscribeChoice[] | null> {
  try {
    const res = await backend('/api/subscribe')
    if (!res.ok) {
      return null
    }
    const body = await res.json()
    return body.groups
  } catch {
    return null
  }
}

export async function subscribe(_state: SubscribeState, formData: FormData): Promise<SubscribeState> {
  const email = String(formData.get('email') || '').trim()
  let groups: string[] | null = null
  if (formData.get('scope') === 'some') {
    groups = formData.getAll('groups').map(String)
    if (groups.length === 0) {
      return { error: 'Pick at least one part of the page, or Everything.', sentTo: null }
    }
  }
  try {
    const res = await backend('/api/subscribe', { method: 'POST', body: JSON.stringify({ email, groups }) })
    if (!res.ok) {
      return { error: await errorText(res), sentTo: null }
    }
  } catch {
    return { error: UNREACHABLE, sentTo: null }
  }
  return { error: null, sentTo: email }
}

export async function confirmSubscription(_state: ConfirmState, formData: FormData): Promise<ConfirmState> {
  const token = String(formData.get('token') || '')
  try {
    const res = await backend('/api/subscribe/confirm', { method: 'POST', body: JSON.stringify({ token }) })
    if (!res.ok) {
      return { error: await errorText(res), email: null, groups: null }
    }
    const body = await res.json()
    return { error: null, email: body.email, groups: body.groups }
  } catch {
    return { error: UNREACHABLE, email: null, groups: null }
  }
}

export async function unsubscribe(_state: UnsubscribeState, formData: FormData): Promise<UnsubscribeState> {
  const token = String(formData.get('token') || '')
  try {
    const res = await backend('/api/unsubscribe/' + encodeURIComponent(token), { method: 'POST' })
    if (!res.ok) {
      return { error: await errorText(res), done: false }
    }
  } catch {
    return { error: UNREACHABLE, done: false }
  }
  return { error: null, done: true }
}
