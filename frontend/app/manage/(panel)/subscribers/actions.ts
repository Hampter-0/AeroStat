'use server'

import { revalidatePath } from 'next/cache'
import type { FormState } from '@/app/manage/actions'
import { errorMessage, manageFetch } from '@/lib/manage'

export async function saveSubscribeSetting(enabled: boolean): Promise<FormState> {
  try {
    await manageFetch('/subscribers/settings', { method: 'PUT', body: JSON.stringify({ enabled }) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/', 'layout')
  if (enabled) {
    return { error: null, success: 'Visitors can subscribe now' }
  }
  return { error: null, success: 'Subscribing is off' }
}

export async function deleteSubscriber(_state: FormState, formData: FormData): Promise<FormState> {
  try {
    await manageFetch('/subscribers/' + encodeURIComponent(String(formData.get('id') || '')), { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/subscribers')
  return { error: null, success: 'Subscriber removed' }
}
