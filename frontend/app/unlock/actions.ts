'use server'

import { cookies, headers } from 'next/headers'
import { redirect } from 'next/navigation'
import type { FormState } from '@/app/manage/actions'
import { visitorHeaders } from '@/lib/manage'
import { pageBase, pageHeaders, pageSlug } from '@/lib/page'
import { pageCookie, safeNext } from '@/lib/page-access'

export async function unlock(_previous: FormState, formData: FormData): Promise<FormState> {
  const password = String(formData.get('password') || '')
  const next = safeNext(String(formData.get('next') || ''), await pageBase())
  if (password === '') {
    return { error: 'Enter the password.', success: null }
  }
  let res: Response
  try {
    const visitor = await visitorHeaders()
    res = await fetch(process.env.API_URL + '/api/page-access', {
      method: 'POST',
      headers: Object.assign({ 'content-type': 'application/json' }, await pageHeaders(), visitor),
      body: JSON.stringify({ password: password }),
      cache: 'no-store',
    })
  } catch {
    return { error: 'Could not reach the server. Try again in a moment.', success: null }
  }
  if (res.status === 401) {
    return { error: 'That password is not right.', success: null }
  }
  if (res.status === 404) {
    redirect(next)
  }
  if (!res.ok) {
    let message = 'Something went wrong. Try again in a moment.'
    try {
      const body = (await res.json()) as { error?: string }
      if (body.error) {
        message = body.error
      }
    } catch {
      return { error: message, success: null }
    }
    return { error: message, success: null }
  }
  const body = (await res.json()) as { token: string }
  const headerStore = await headers()
  const store = await cookies()
  store.set(pageCookie(await pageSlug()), body.token, {
    httpOnly: true,
    sameSite: 'lax',
    secure: headerStore.get('x-forwarded-proto') === 'https',
    path: '/',
    maxAge: 60 * 60 * 24 * 30,
  })
  redirect(next)
}
