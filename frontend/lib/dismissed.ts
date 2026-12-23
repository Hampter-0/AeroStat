import { cookies } from 'next/headers'
import { readCookie } from './old-names'

export const DISMISSED_COOKIE = 'aerostatus_dismissed'
export const MAX_DISMISSED = 30

export async function readDismissed(): Promise<string[]> {
  const store = await cookies()
  const value = readCookie(store, DISMISSED_COOKIE)
  if (!value) {
    return []
  }
  return value.split('|').filter(function (key) {
    return key.length > 0
  })
}
