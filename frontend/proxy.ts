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

export async function proxy(request: NextRequest) {
  let res: Response
  try {
    res = await fetch(process.env.API_URL + '/api/page-access/check', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ token: cookieValue(request, PAGE_COOKIE), session: cookieValue(request, SESSION_COOKIE) }),
      cache: 'no-store',
    })
  } catch {
    return NextResponse.next()
  }
  if (res.status === 204) {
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
    return new NextResponse('This status page is private.\n', {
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
