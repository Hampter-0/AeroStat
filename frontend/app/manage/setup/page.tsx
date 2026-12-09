import { redirect } from 'next/navigation'
import LoginShell from '@/components/manage/LoginShell'
import SetupWizard, { type SetupStep } from '@/components/manage/setup/SetupWizard'
import { getSiteConfig } from '@/lib/branding'
import { getCurrentUser, manageFetch } from '@/lib/manage'

export const metadata = {
  title: 'Set up AeroStat',
}

const LATER_STEPS: SetupStep[] = ['site', 'email', 'alerts', 'service', 'done']

export default async function SetupPage({ searchParams }: { searchParams: Promise<{ step?: string }> }) {
  const { step } = await searchParams
  const user = await getCurrentUser()
  let needed = false
  try {
    const state = await manageFetch<{ needed: boolean }>('/setup')
    needed = state.needed
  } catch {
    needed = false
  }

  let start: SetupStep = 'code'
  if (!needed) {
    if (!user) {
      redirect('/manage/login')
    }
    let later: SetupStep | null = null
    for (const option of LATER_STEPS) {
      if (option === step) {
        later = option
      }
    }
    if (!later || !user.is_admin) {
      redirect('/manage')
    }
    start = later
  }

  const config = await getSiteConfig()
  let ownerEmail = ''
  if (user && user.email) {
    ownerEmail = user.email
  }

  const timezones = Intl.supportedValuesOf('timeZone')
  if (!timezones.includes('UTC')) {
    timezones.unshift('UTC')
  }

  return (
    <LoginShell wide>
      <SetupWizard start={start} siteName={config.siteName} ownerEmail={ownerEmail} timezones={timezones} />
    </LoginShell>
  )
}
