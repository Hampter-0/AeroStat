import { cookies, headers } from 'next/headers'
import { SESSION_COOKIE } from '@/lib/manage'
import { oldName } from '@/lib/old-names'

export async function setSessionCookie(token: string, expiresAt: string) {
  const headerStore = await headers()
  const store = await cookies()
  store.set(SESSION_COOKIE, token, {
    httpOnly: true,
    sameSite: 'lax',
    secure: headerStore.get('x-forwarded-proto') === 'https',
    path: '/',
    expires: new Date(expiresAt),
  })
  store.delete(oldName(SESSION_COOKIE))
}
