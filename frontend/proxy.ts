import { NextResponse, type NextRequest } from 'next/server'
import { PAGE_COOKIE } from '@/lib/page-access'
import { SESSION_COOKIE } from '@/lib/manage'

function cookieValue(request: NextRequest, name: string): string {
  const cookie = request.cookies.get(name)
  if (!cookie) {
    return ''
  }
  return cookie.value
}

/** How long a "the page is public" answer is trusted, so a public page doesn't ask the backend on every request. */
const PUBLIC_FOR_MS = 5000

let publicUntil = 0

/** Keeps a private status page closed: only the page cookie, a panel session or an API key with the Status API scope get in. */
export async function proxy(request: NextRequest) {
  if (Date.now() < publicUntil) {
    return NextResponse.next()
  }
  const headers: Record<string, string> = { 'content-type': 'application/json' }
  const authorization = request.headers.get('authorization')
  if (authorization) {
    headers.authorization = authorization
  }
  let res: Response
  try {
    res = await fetch(process.env.API_URL + '/api/page-access/check', {
      method: 'POST',
      headers: headers,
      body: JSON.stringify({ token: cookieValue(request, PAGE_COOKIE), session: cookieValue(request, SESSION_COOKIE) }),
      cache: 'no-store',
    })
  } catch {
    return NextResponse.next()
  }
  if (res.status === 204) {
    publicUntil = Date.now() + PUBLIC_FOR_MS
    return NextResponse.next()
  }
  if (res.status === 200) {
    const response = NextResponse.next()
    response.headers.set('X-Robots-Tag', 'noindex, nofollow')
    return response
  }
  if (res.status !== 401) {
    return NextResponse.next()
  }
  const path = request.nextUrl.pathname
  if (path.startsWith('/api/') || path.startsWith('/og/') || request.method !== 'GET') {
    return new NextResponse('This status page is private. Send an API key with the Status API scope as: Authorization: Bearer <key>\n', {
      status: 401,
      headers: { 'content-type': 'text/plain; charset=utf-8', 'X-Robots-Tag': 'noindex, nofollow' },
    })
  }
  const target = new URL('/unlock', request.url)
  if (path !== '/') {
    target.searchParams.set('next', path + request.nextUrl.search)
  }
  return NextResponse.redirect(target)
}

export const config = {
  matcher: ['/((?!_next/|manage|unlock|brand|api/push/|api/unsubscribe/|unsubscribe|calendar/|metrics|favicon\\.ico).*)'],
}
