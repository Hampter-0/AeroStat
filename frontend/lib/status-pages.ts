export interface StatusPageRow {
  id: number
  name: string
  slug: string
  domain: string | null
  address: string | null
  private: boolean
  services: number
  subscribers: number
}

export interface StatusPageDetail {
  id: number
  name: string
  slug: string
  domain: string | null
  address: string | null
  description: string | null
  contact_url: string | null
  theme: string | null
  primary_color: string | null
  hidden_notices: string[]
  subscribe_email: boolean
  private: boolean
  has_password: boolean
  services: string[]
  logo_version: number | null
  favicon_version: number | null
}

/** Where the panel links to. Without a status page address only the path on this site is known. */
export function pageAddress(page: { address: string | null; slug: string }): string {
  if (page.address) {
    return page.address
  }
  return '/s/' + page.slug
}
