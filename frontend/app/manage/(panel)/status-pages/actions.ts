'use server'

import { revalidatePath } from 'next/cache'
import { headers } from 'next/headers'
import { redirect } from 'next/navigation'
import type { FormState } from '@/app/manage/actions'
import { flash } from '@/lib/flash'
import { errorMessage, manageFetch } from '@/lib/manage'
import { hiddenFromForm } from '@/lib/notices'

function text(formData: FormData, key: string): string {
  return String(formData.get(key) || '').trim()
}

/** The domain this panel is open on. */
async function currentHost(): Promise<string> {
  const store = await headers()
  const host = store.get('x-forwarded-host') || store.get('host') || ''
  return host.split(',')[0].trim().toLowerCase().replace(/:\d+$/, '')
}

export async function saveStatusPage(_state: FormState, formData: FormData): Promise<FormState> {
  const id = text(formData, 'id')
  const domain = text(formData, 'domain')
  const typedHost = domain.toLowerCase().replace(/^https?:\/\//, '').replace(/\/+$/, '')
  if (typedHost !== '' && typedHost === (await currentHost())) {
    return { error: 'You use this domain for the panel right now. The panel only works on the main status page, so give this page another domain.', success: null }
  }

  const hidden = hiddenFromForm(formData)
  let hiddenNotices: string[] = []
  if (hidden) {
    hiddenNotices = hidden.split(',')
  }
  // Left out when the services could not be shown, so saving doesn't remove them all.
  let services: string[] | undefined = undefined
  if (formData.get('services_form') === '1') {
    services = formData.getAll('services').map(String)
  }
  let accent = ''
  if (formData.get('own_accent') === 'on') {
    accent = text(formData, 'primary_color')
  }
  const body = JSON.stringify({
    name: text(formData, 'name'),
    slug: text(formData, 'slug'),
    domain: domain,
    description: text(formData, 'description'),
    contact_url: text(formData, 'contact_url'),
    theme: text(formData, 'theme'),
    primary_color: accent,
    hidden_notices: hiddenNotices,
    subscribe_email: formData.get('subscribe_email') === 'on',
    private: formData.get('private') === 'on',
    password: String(formData.get('password') || ''),
    services: services,
  })

  let createdId = ''
  try {
    if (id) {
      await manageFetch('/status-pages/' + encodeURIComponent(id), { method: 'PATCH', body: body })
    } else {
      const created = await manageFetch<{ id: number }>('/status-pages', { method: 'POST', body: body })
      createdId = String(created.id)
    }
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/', 'layout')
  if (createdId) {
    await flash('Status page added')
    redirect('/manage/status-pages/' + createdId)
  }
  return { error: null, success: 'Saved' }
}

export async function deleteStatusPage(_state: FormState, formData: FormData): Promise<FormState> {
  try {
    await manageFetch('/status-pages/' + encodeURIComponent(text(formData, 'id')), { method: 'DELETE' })
  } catch (error) {
    return { error: errorMessage(error), success: null }
  }
  revalidatePath('/', 'layout')
  await flash('Status page deleted')
  redirect('/manage/status-pages')
}
