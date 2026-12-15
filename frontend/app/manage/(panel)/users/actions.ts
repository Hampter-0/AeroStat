'use server'

import { revalidatePath } from 'next/cache'
import { redirect } from 'next/navigation'
import type { FormState } from '@/app/manage/actions'
import { errorMessage, manageFetch } from '@/lib/manage'
import { flash } from '@/lib/flash'

function text(formData: FormData, key: string): string {
  return String(formData.get(key) || '')
}

function permissions(formData: FormData): string[] {
  const list: string[] = []
  for (const value of formData.getAll('permissions')) {
    list.push(String(value))
  }
  return list
}

function roleIds(formData: FormData): number[] {
  const ids: number[] = []
  for (const value of formData.getAll('role_ids')) {
    const id = Number(value)
    if (Number.isInteger(id)) {
      ids.push(id)
    }
  }
  return ids
}

export async function createUser(_state: FormState, formData: FormData): Promise<FormState> {
  try {
    await manageFetch('/users', {
      method: 'POST',
      body: JSON.stringify({
        username: text(formData, 'username'),
        password: text(formData, 'password'),
        email: text(formData, 'email').trim(),
        role_ids: roleIds(formData),
        super_user: formData.get('super_user') === 'on',
        permissions: permissions(formData),
        two_factor_required: formData.get('two_factor_required') === 'on',
      }),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/users')
  await flash('User created')
  redirect('/manage/users')
}

export async function updateUser(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  const body: {
    email: string
    role_ids: number[]
    super_user: boolean
    permissions: string[]
    two_factor_required: boolean
    suspended: boolean
    password?: string
  } = {
    email: text(formData, 'email').trim(),
    role_ids: roleIds(formData),
    super_user: formData.get('super_user') === 'on',
    permissions: permissions(formData),
    two_factor_required: formData.get('two_factor_required') === 'on',
    suspended: formData.get('suspended') === 'on',
  }
  const password = text(formData, 'password')
  if (password) {
    body.password = password
  }
  try {
    await manageFetch('/users/' + encodeURIComponent(id), { method: 'PATCH', body: JSON.stringify(body) })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage', 'layout')
  return { error: null, success: 'Saved' }
}

export async function deleteUser(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  try {
    await manageFetch('/users/' + encodeURIComponent(id), { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/users')
  await flash('User deleted')
  redirect('/manage/users')
}

export interface InviteState extends FormState {
  link?: string | null
  path?: string
  emailed?: boolean
  email?: string
}

export async function inviteUser(_state: InviteState, formData: FormData): Promise<InviteState> {
  const email = text(formData, 'email').trim()
  let created: { link: string | null; path: string; emailed: boolean }
  try {
    created = await manageFetch<{ link: string | null; path: string; emailed: boolean }>('/users/invites', {
      method: 'POST',
      body: JSON.stringify({
        email: email,
        role_ids: roleIds(formData),
        super_user: formData.get('super_user') === 'on',
        permissions: permissions(formData),
        two_factor_required: formData.get('two_factor_required') === 'on',
      }),
    })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/manage/users')
  let success = 'Invite created'
  if (created.emailed) {
    success = 'Invite sent to ' + email
  }
  return { error: null, success: success, link: created.link, path: created.path, emailed: created.emailed, email: email }
}

export async function withdrawInvite(id: number): Promise<{ error: string | null }> {
  try {
    await manageFetch('/users/invites/' + id, { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error) }
  }
  revalidatePath('/manage/users')
  return { error: null }
}
