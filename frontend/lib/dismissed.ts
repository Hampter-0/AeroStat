import { cookies } from 'next/headers'

export const DISMISSED_COOKIE = 'aerostat_dismissed'
export const MAX_DISMISSED = 30

export async function readDismissed(): Promise<string[]> {
  const store = await cookies()
  const value = store.get(DISMISSED_COOKIE)
  if (!value) {
    return []
  }
  return value.value.split('|').filter(function (key) {
    return key.length > 0
  })
}
