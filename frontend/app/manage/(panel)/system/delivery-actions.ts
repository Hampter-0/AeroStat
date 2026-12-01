'use server'

import { revalidatePath } from 'next/cache'
import type { DeliveryDetail } from '@/lib/deliveries'
import { errorMessage, manageFetch } from '@/lib/manage'

export async function getDelivery(id: number): Promise<{ delivery: DeliveryDetail | null; error: string | null }> {
  try {
    const delivery = await manageFetch<DeliveryDetail>('/deliveries/' + id)
    return { delivery: delivery, error: null }
  } catch (error) {
    return { delivery: null, error: errorMessage(error) }
  }
}

export async function retryDelivery(id: number): Promise<{ error: string | null }> {
  try {
    await manageFetch('/deliveries/' + id + '/retry', { method: 'POST' })
  } catch (error) {
    revalidatePath('/manage/system')
    return { error: errorMessage(error) }
  }
  revalidatePath('/manage/system')
  return { error: null }
}
