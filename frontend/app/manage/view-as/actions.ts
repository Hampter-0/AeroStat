'use server'

import { cookies, headers } from 'next/headers'
import { redirect } from 'next/navigation'
import type { FormState } from '@/app/manage/actions'
import { failed } from '@/lib/form-data'
import { ADMIN_COOKIE, SESSION_COOKIE, getSessionToken, manageFetch } from '@/lib/manage'
import { oldName } from '@/lib/old-names'

export async function startViewAs(_state: FormState, formData: FormData): Promise<FormState> {
  const id = Number(formData.get('id'))
  let result: { token: string; expires_at: string }
  try {
    result = await manageFetch<{ token: string; expires_at: string }>('/users/' + id + '/view-as', { method: 'POST' })
  } catch (error) {
    return failed(error)
  }
  const own = await getSessionToken()
  const headerStore = await headers()
  const store = await cookies()
  const secure = headerStore.get('x-forwarded-proto') === 'https'
  if (own) {
    store.set(ADMIN_COOKIE, own, { httpOnly: true, sameSite: 'lax', secure: secure, path: '/', maxAge: 60 * 60 * 2 })
  }
  store.set(SESSION_COOKIE, result.token, { httpOnly: true, sameSite: 'lax', secure: secure, path: '/', expires: new Date(result.expires_at) })
  store.delete(oldName(SESSION_COOKIE))
  redirect('/manage')
}

export async function stopViewAs() {
  try {
    await manageFetch('/view-as/stop', { method: 'POST' })
  } catch {
    console.error('Could not end the view-as session, switching back anyway')
  }
  const headerStore = await headers()
  const store = await cookies()
  const admin = store.get(ADMIN_COOKIE)
  if (!admin) {
    store.delete(SESSION_COOKIE)
    redirect('/manage/login')
  }
  const secure = headerStore.get('x-forwarded-proto') === 'https'
  store.set(SESSION_COOKIE, admin.value, { httpOnly: true, sameSite: 'lax', secure: secure, path: '/', maxAge: 60 * 60 * 24 * 30 })
  store.delete(ADMIN_COOKIE)
  redirect('/manage/users')
}
