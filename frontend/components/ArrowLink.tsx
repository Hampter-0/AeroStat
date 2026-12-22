import { PageLink } from '@/components/PageBase'
import type { ReactNode } from 'react'
import { Arrow } from '@/components/icons'

export default function ArrowLink({ href, className, children }: { href: string; className?: string; children: ReactNode }) {
  let linkClass = 'link-button'
  if (className) {
    linkClass = className
  }
  return (
    <PageLink href={href} className={linkClass}>
      {children} <Arrow />
    </PageLink>
  )
}
