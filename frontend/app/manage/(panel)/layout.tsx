import Script from 'next/script'
import { cookies } from 'next/headers'
import type { ReactNode } from 'react'
import ManageSidebar from '@/components/manage/ManageSidebar'
import ConfirmProvider from '@/components/manage/confirm/Confirm'
import UnsavedFormsGuard from '@/components/manage/UnsavedFormsGuard'
import ToastProvider from '@/components/manage/toast/Toasts'
import { getSiteConfig } from '@/lib/branding'
import { User } from '@/components/icons'
import { requireUser } from '@/lib/manage'
import { getVersionInfo } from '@/lib/version'

export const metadata = {
  title: 'Manage',
}

export default async function PanelLayout({ children }: { children: ReactNode }) {
  const user = await requireUser(true)
  const config = await getSiteConfig()
  const version = await getVersionInfo()
  const store = await cookies()
  const safe = store.get('aerostat_safe')?.value === '1'

  let code = null
  if (!safe) {
    code = config
  }

  return (
    <ToastProvider>
      <ConfirmProvider>
        <UnsavedFormsGuard />
        {code && code.panelCss && <style id="panel-css" dangerouslySetInnerHTML={{ __html: code.panelCss }} />}
        <div className="manage-shell">
          <ManageSidebar siteName={config.siteName} user={user} version={version} />
          <div className="manage-content">
            {user.impersonated_by && (
              <div className="safe-mode-banner view-as-banner" role="status">
                <User />
                <span>
                  You are viewing the panel as <strong>{user.username}</strong>, signed in as {user.impersonated_by.username}. What you change here
                  changes their account, and the activity log notes that it was you. Security settings can&apos;t be changed meanwhile. To go back,
                  open the account menu at the top right and choose <strong>Stop viewing</strong>.
                </span>
              </div>
            )}
            {safe && (
              <form className="safe-mode-banner" action="/manage/safe" method="get">
                <span>Safe mode: code themes are off in the panel for this browser.</span>
                <input type="hidden" name="off" value="1" />
                <button type="submit">Leave safe mode</button>
              </form>
            )}
            {code && code.panelHeader && <div id="panel-header" dangerouslySetInnerHTML={{ __html: code.panelHeader }} />}
            {children}
            {code && code.panelFooter && <div id="panel-footer" dangerouslySetInnerHTML={{ __html: code.panelFooter }} />}
          </div>
        </div>
        {code && code.panelJs && (
          <Script id="panel-js" strategy="afterInteractive">
            {code.panelJs}
          </Script>
        )}
      </ConfirmProvider>
    </ToastProvider>
  )
}
