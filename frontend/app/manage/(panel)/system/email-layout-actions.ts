'use server'

import { revalidatePath } from 'next/cache'
import type { FormState } from '@/app/manage/actions'
import { failed } from '@/lib/form-data'
import { errorMessage, manageFetch } from '@/lib/manage'

export async function previewEmailLayout(header: string, footer: string, css: string): Promise<{ html: string; error: string | null }> {
  try {
    const result = await manageFetch<{ html: string }>('/email/layout/preview', {
      method: 'POST',
      body: JSON.stringify({ header: header, footer: footer, css: css }),
    })
    return { html: result.html, error: null }
  } catch (error) {
    return { html: '', error: errorMessage(error) }
  }
}

export async function saveEmailSettings(formData: FormData): Promise<FormState> {
  const field = function (name: string): string {
    return String(formData.get(name) || '')
  }
  const settings: Record<string, string | boolean> = {
    disabled: formData.get('disabled') === 'on',
    host: field('host'),
    port: field('port'),
    encryption: field('encryption'),
    username: field('username'),
    from_address: field('from_address'),
    from_name: field('from_name'),
  }
  if (formData.get('remove_password') === 'on') {
    settings.password = ''
  } else if (field('password') !== '') {
    settings.password = field('password')
  }
  try {
    await manageFetch('/email/settings', { method: 'PUT', body: JSON.stringify(settings) })
    await manageFetch('/email/layout', {
      method: 'PUT',
      body: JSON.stringify({ header: field('header'), footer: field('footer'), css: field('css') }),
    })
  } catch (error) {
    return failed(error)
  }
  revalidatePath('/manage/system')
  return { error: null, success: 'Saved' }
}
