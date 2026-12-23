'use server'

import { redirect } from 'next/navigation'
import type { FormState } from '@/app/manage/actions'
import { flash } from '@/lib/flash'
import { failed } from '@/lib/form-data'
import { manageFetch } from '@/lib/manage'

export async function requestPasswordReset(_state: FormState, formData: FormData): Promise<FormState> {
  const email = String(formData.get('email') || '').trim()
  try {
    await manageFetch('/password-reset', { method: 'POST', body: JSON.stringify({ email: email }) })
  } catch (error) {
    return failed(error)
  }
  return {
    error: null,
    success: 'If an account uses ' + email + ', we sent it a link to choose a new password. It works for 30 minutes.',
  }
}

export async function confirmPasswordReset(_state: FormState, formData: FormData): Promise<FormState> {
  const token = String(formData.get('token') || '')
  const password = String(formData.get('password') || '')
  const repeat = String(formData.get('repeat') || '')
  if (password !== repeat) {
    return { error: 'The passwords don’t match.', success: null }
  }
  try {
    await manageFetch('/password-reset/confirm', {
      method: 'POST',
      body: JSON.stringify({ token: token, password: password }),
    })
  } catch (error) {
    return failed(error)
  }
  await flash('Your password is changed. Sign in with your new password.')
  redirect('/manage/login')
}
