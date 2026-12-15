import type { Metadata } from 'next'
import AcceptInviteForm from '@/components/manage/AcceptInviteForm'
import LoginBackLink from '@/components/manage/LoginBackLink'
import LoginHeading from '@/components/manage/LoginHeading'
import LoginShell from '@/components/manage/LoginShell'
import { manageFetch } from '@/lib/manage'

export const metadata: Metadata = {
  title: 'Create your account',
  referrer: 'no-referrer',
  robots: { index: false, follow: false },
}

interface InviteCheck {
  valid: boolean
  email: string | null
  site_name: string
}

export default async function InvitePage({ searchParams }: { searchParams: Promise<{ token?: string }> }) {
  const { token } = await searchParams
  let check: InviteCheck = { valid: false, email: null, site_name: '' }
  if (token) {
    try {
      check = await manageFetch<InviteCheck>('/invites/check?token=' + encodeURIComponent(token))
    } catch {
      check = { valid: false, email: null, site_name: '' }
    }
  }

  let title = 'Create your account'
  let subtitle = 'Pick a username and password'
  if (!check.valid) {
    title = 'Invite not valid'
    subtitle = 'This link can’t be used anymore'
  } else if (check.site_name) {
    subtitle = 'You’re invited to ' + check.site_name + '. Pick a username and password.'
  }

  return (
    <LoginShell>
      <LoginHeading title={title} subtitle={subtitle} />
      <div className="manage-login-card">
        {check.valid && token && check.email && <AcceptInviteForm token={token} email={check.email} />}
        {!check.valid && (
          <div className="manage-form">
            <p className="form-error" role="alert">
              This invite has expired or was already used. Invites work once, for 7 days. Ask the person who invited you for a new one.
            </p>
          </div>
        )}
        {!check.valid && <LoginBackLink label="Login" />}
      </div>
    </LoginShell>
  )
}
