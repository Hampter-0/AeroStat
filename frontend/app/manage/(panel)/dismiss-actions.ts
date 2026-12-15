'use server'

import { cookies } from 'next/headers'
import { revalidatePath } from 'next/cache'
import type { FormState } from '@/app/manage/actions'
import { DISMISSED_COOKIE, MAX_DISMISSED, readDismissed } from '@/lib/dismissed'

export async function dismissNotice(_state: FormState, formData: FormData): Promise<FormState> {
  const key = String(formData.get('key') || '').replace(/\|/g, '').slice(0, 300)
  if (!key) {
    return { error: 'Nothing to dismiss', success: null }
  }
  const keys = await readDismissed()
  if (!keys.includes(key)) {
    keys.push(key)
  }
  const store = await cookies()
  store.set(DISMISSED_COOKIE, keys.slice(-MAX_DISMISSED).join('|'), {
    path: '/manage',
    httpOnly: true,
    sameSite: 'lax',
    maxAge: 60 * 60 * 24 * 365,
  })
  revalidatePath('/manage')
  return { error: null, success: 'Notice dismissed' }
}
