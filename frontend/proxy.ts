import { NextResponse, type NextRequest } from 'next/server'
import { BASE_HEADER, PAGE_HEADER, pageCookie } from '@/lib/page-access'
import { SESSION_COOKIE } from '@/lib/manage'

function cookieValue(request: NextRequest, name: string): string {
  const cookie = request.cookies.get(name)
  if (!cookie) {
    return ''
  }
  return cookie.value
}

interface PageLookup {
  page: string | null
  own_domain: boolean
  private: boolean
}

/** How long an address keeps its page, so a busy status page doesn't ask the backend on every request. */
const LOOKUP_FOR_MS = 5000
const MAX_LOOKUPS = 500
const lookups = new Map<string, { until: number; found: PageLookup | 'unknown' }>()

/** Not a valid slug, so the backend refuses every answer and the visitor sees that the status is unavailable. */
const NO_PAGE = '!'

/** Which status page an address is. Uses the last answer when the backend is away for a moment, and null when there is none. */
async function lookup(host: string, slug: string): Promise<PageLookup | 'unknown' | null> {
  const key = host + '|' + slug
  const known = lookups.get(key)
  if (known && Date.now() < known.until) {
    return known.found
  }
  let found: PageLookup | 'unknown' | null = null
  try {
    const params = new URLSearchParams({ host: host, slug: slug })
    const res = await fetch(process.env.API_URL + '/api/page-lookup?' + params.toString(), { cache: 'no-store' })
    if (res.ok) {
      found = (await res.json()) as PageLookup
    } else if (res.status === 404) {
      found = 'unknown'
    }
  } catch {
    found = null
  }
  if (found === null) {
    if (known) {
      return known.found
    }
    return null
  }
  if (lookups.size >= MAX_LOOKUPS) {
    lookups.clear()
  }
  lookups.set(key, { until: Date.now() + LOOKUP_FOR_MS, found: found })
  return found
}

function requestHost(request: NextRequest): string {
  const host = request.headers.get('x-forwarded-host') || request.headers.get('host') || ''
  return host.split(',')[0].trim().toLowerCase().replace(/:\d+$/, '')
}

function isUnder(path: string, parts: string[]): boolean {
  return parts.some(function (part) {
    return path === part || path.startsWith(part + '/')
  })
}

/** Work on the main address only. */
const MAIN_ONLY = ['/manage', '/metrics', '/calendar', '/api/push', '/s']

/** Open on a private page too: the password form, its logo, links from emails, and parts with a key of their own. */
const ALWAYS_OPEN = ['/manage', '/metrics', '/calendar', '/api/push', '/unlock', '/branding', '/unsubscribe', '/api/unsubscribe']

async function checkAccess(request: NextRequest, slug: string | null): Promise<number> {
  const headers: Record<string, string> = { 'content-type': 'application/json' }
  if (slug) {
    headers[PAGE_HEADER] = slug
  }
  const authorization = request.headers.get('authorization')
  if (authorization) {
    headers.authorization = authorization
  }
  try {
    const res = await fetch(process.env.API_URL + '/api/page-access/check', {
      method: 'POST',
      headers: headers,
      body: JSON.stringify({ token: cookieValue(request, pageCookie(slug)), session: cookieValue(request, SESSION_COOKIE) }),
      cache: 'no-store',
    })
    return res.status
  } catch {
    return 503
  }
}

/**
 * Works out which status page a visitor is on, from the domain or from /s/<slug>, and passes that on in
 * headers. Also keeps a private page closed: only its cookie, a panel session or an API key with the
 * Status API scope get in.
 */
export async function proxy(request: NextRequest) {
  const headers = new Headers(request.headers)
  headers.delete(PAGE_HEADER)
  headers.delete(BASE_HEADER)

  let path = request.nextUrl.pathname
  let base = ''
  function forward(): NextResponse {
    if (path === request.nextUrl.pathname) {
      return NextResponse.next({ request: { headers: headers } })
    }
    const target = request.nextUrl.clone()
    target.pathname = path
    return NextResponse.rewrite(target, { request: { headers: headers } })
  }

  const host = requestHost(request)
  const match = /^\/s\/([^/]+)(\/.*)?$/.exec(path)
  let slug = ''
  if (match) {
    slug = match[1]
  }
  let found = await lookup(host, slug)
  if (found === 'unknown') {
    found = await lookup(host, '')
  } else if (found && found.page && !found.own_domain && match) {
    base = '/s/' + slug
    path = match[2] || '/'
  }
  if (found === null || found === 'unknown') {
    headers.set(PAGE_HEADER, NO_PAGE)
    return forward()
  }

  if (found.page) {
    headers.set(PAGE_HEADER, found.page)
    headers.set(BASE_HEADER, base)
    if (isUnder(path, MAIN_ONLY)) {
      path = '/s/not-found'
    }
  }
  if (!found.private || isUnder(path, ALWAYS_OPEN)) {
    return forward()
  }

  const access = await checkAccess(request, found.page)
  if (access === 204) {
    return forward()
  }
  if (access === 200) {
    const response = forward()
    response.headers.set('X-Robots-Tag', 'noindex, nofollow')
    return response
  }
  if (access !== 401) {
    headers.set(PAGE_HEADER, NO_PAGE)
    return forward()
  }
  if (path.startsWith('/api/') || path.startsWith('/og/') || request.method !== 'GET') {
    return new NextResponse('This status page is private. Send an API key with the Status API scope as: Authorization: Bearer <key>\n', {
      status: 401,
      headers: { 'content-type': 'text/plain; charset=utf-8', 'X-Robots-Tag': 'noindex, nofollow' },
    })
  }
  const target = new URL(base + '/unlock', request.url)
  if (path !== '/') {
    target.searchParams.set('next', base + path + request.nextUrl.search)
  }
  return NextResponse.redirect(target)
}

export const config = {
  // Backups can be bigger than the body a proxy passes on.
  matcher: ['/((?!_next/|brand/|favicon\\.ico|manage/backups/upload).*)'],
}
