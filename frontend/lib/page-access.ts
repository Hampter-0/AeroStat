const PAGE_COOKIE = 'aerostatus_page'

/** The slug of an extra status page. Only the proxy sets these headers, it removes the ones a visitor sends. */
export const PAGE_HEADER = 'x-aerostatus-page'

/** The path in front of every link of that page, like /s/shop. Empty on its own domain. */
export const BASE_HEADER = 'x-aerostatus-base'

/** The cookie that opens a private page. Every page has its own. */
export function pageCookie(slug: string | null | undefined): string {
  if (!slug) {
    return PAGE_COOKIE
  }
  return PAGE_COOKIE + '_' + slug
}

export function safeNext(next: string | null | undefined, base: string): string {
  if (!next || !next.startsWith('/') || next.startsWith('//') || next.startsWith('/\\')) {
    return base || '/'
  }
  return next
}
