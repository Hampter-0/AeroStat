'use server'

import { redirect } from 'next/navigation'
import type { FormState } from '@/app/manage/actions'
import { flash } from '@/lib/flash'
import { errorMessage, manageFetch } from '@/lib/manage'

export async function acceptInvite(_state: FormState, formData: FormData): Promise<FormState> {
  const token = String(formData.get('token') || '')
  const username = String(formData.get('username') || '').trim()
  const password = String(formData.get('password') || '')
  const repeat = String(formData.get('repeat') || '')
  if (password !== repeat) {
    return { error: 'The passwords don’t match.', success: null }
  }
  try {
    await manageFetch('/invites/accept', {
      method: 'POST',
      body: JSON.stringify({ token: token, username: username, password: password }),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  await flash('Your account is ready. Sign in with your username and password.')
  redirect('/manage/login')
}
