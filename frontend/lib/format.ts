export function formatStatus(status: string) {
  const text = status.replace('_', ' ')
  return text.charAt(0).toUpperCase() + text.slice(1)
}

/** "1 service" or "3 services". `many` is for words that don't just get an s. */
export function plural(count: number, one: string, many: string = one + 's'): string {
  if (count === 1) {
    return '1 ' + one
  }
  return count + ' ' + many
}
