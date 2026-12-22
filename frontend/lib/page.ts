import { headers } from 'next/headers'
import { BASE_HEADER, PAGE_HEADER } from './page-access'

/** The slug of the extra status page this request is for, or null for the main page. */
export async function pageSlug(): Promise<string | null> {
  return (await headers()).get(PAGE_HEADER)
}

/** Goes in front of links to other parts of this status page. */
export async function pageBase(): Promise<string> {
  return (await headers()).get(BASE_HEADER) || ''
}

/** Tells the backend which status page an answer is for. Without it the backend answers for the main page. */
export async function pageHeaders(): Promise<Record<string, string>> {
  const slug = await pageSlug()
  if (slug === null) {
    return {}
  }
  return { [PAGE_HEADER]: slug }
}

/** A GET to the public API for the status page of this request. */
export async function pageFetch(path: string): Promise<Response> {
  return fetch(process.env.API_URL + path, { headers: await pageHeaders(), cache: 'no-store' })
}
