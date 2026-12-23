interface CookieReader {
  get(name: string): { value: string } | undefined
}

/** The name of a cookie or stored value from before 0.48. */
export function oldName(name: string): string {
  return name.replace(/^aerostatus/, 'aerostat')
}

/** Reads a cookie, also when it was saved under its old name, so nobody has to sign in or choose again. */
export function readCookie(store: CookieReader, name: string): string | undefined {
  const cookie = store.get(name) || store.get(oldName(name))
  if (!cookie) {
    return undefined
  }
  return cookie.value
}
