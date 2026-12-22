import type { Metadata } from 'next'
import { redirect } from 'next/navigation'
import LoginShell from '@/components/manage/LoginShell'
import UnlockForm from '@/components/UnlockForm'
import { getSiteConfig } from '@/lib/branding'
import { pageBase } from '@/lib/page'
import { safeNext } from '@/lib/page-access'

export const metadata: Metadata = {
  title: 'Private status page',
  robots: { index: false, follow: false },
}

export default async function UnlockPage({ searchParams }: { searchParams: Promise<{ next?: string }> }) {
  const config = await getSiteConfig()
  const params = await searchParams
  const next = safeNext(params.next, await pageBase())
  if (!config.privatePage) {
    redirect(next)
  }
  return (
    <LoginShell>
      <UnlockForm next={next} siteName={config.siteName} />
    </LoginShell>
  )
}
