'use server'

import { revalidatePath } from 'next/cache'
import { errorMessage, manageFetch } from '@/lib/manage'

export interface CreateKeyState {
  error: string | null
  key: string | null
  scopes: string[]
}

export async function createApiKey(_state: CreateKeyState, formData: FormData): Promise<CreateKeyState> {
  const name = String(formData.get('name') || '').trim()
  const days = String(formData.get('expires_days') || '').trim()
  const scopes = formData.getAll('scopes').map(String)
  let expiresDays: number | null = null
  if (days !== '') {
    expiresDays = Number(days)
  }
  let key = ''
  try {
    const created = await manageFetch<{ id: number; key: string }>('/api-keys', { method: 'POST', body: JSON.stringify({ name: name, expires_days: expiresDays, scopes: scopes }) })
    key = created.key
  } catch (error) {
    return { error: errorMessage(error), key: null, scopes: scopes }
  }
  revalidatePath('/manage/system')
  return { error: null, key: key, scopes: scopes }
}

export async function revokeApiKey(id: number): Promise<{ error: string | null }> {
  try {
    await manageFetch('/api-keys/' + id, { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error) }
  }
  revalidatePath('/manage/system')
  return { error: null }
}
