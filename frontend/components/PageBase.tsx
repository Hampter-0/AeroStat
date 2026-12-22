'use client'

import Link from 'next/link'
import { createContext, useContext, type ComponentProps, type ReactNode } from 'react'

const Base = createContext('')

/** Links inside go to the status page at `base`, like /s/shop. */
export default function PageBase({ base, children }: { base: string; children: ReactNode }) {
  return <Base.Provider value={base}>{children}</Base.Provider>
}

export function usePageBase(): string {
  return useContext(Base)
}

/** The address of a path on the current status page. */
export function withBase(base: string, path: string): string {
  if (base !== '' && path === '/') {
    return base
  }
  return base + path
}

/** A link to another part of the current status page. In the panel there is no base, so it is a normal link. */
export function PageLink({ href, ...props }: Omit<ComponentProps<typeof Link>, 'href'> & { href: string }) {
  return <Link href={withBase(usePageBase(), href)} {...props} />
}
