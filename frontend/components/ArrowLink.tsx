import Link from 'next/link'
import type { ReactNode } from 'react'
import { Arrow } from '@/components/icons'

export default function ArrowLink({ href, className, children }: { href: string; className?: string; children: ReactNode }) {
  let linkClass = 'link-button'
  if (className) {
    linkClass = className
  }
  return (
    <Link href={href} className={linkClass}>
      {children} <Arrow />
    </Link>
  )
}
