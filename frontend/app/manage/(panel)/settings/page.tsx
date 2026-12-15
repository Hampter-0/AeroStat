import Link from 'next/link'
import { headers } from 'next/headers'
import { clientIp } from '@/lib/client-ip'
import { redirect } from 'next/navigation'
import NotificationsForm from '@/components/manage/settings/NotificationsForm'
import TemplateList from '@/components/manage/settings/TemplateList'
import EmailSettings, { type EmailLayoutData } from '@/components/manage/system/EmailSettings'
import type { EmailInfo } from '@/lib/email'
import type { CodeTheme } from '@/lib/code-themes'
import DockerHosts from '@/components/manage/settings/DockerHosts'
import type { DockerHostsResponse } from '@/lib/docker'
import { envDefaults, getSiteConfig } from '@/lib/branding'
import { can, manageFetch, requireUser } from '@/lib/manage'
import type { NotificationSettings, TemplatesView } from '@/lib/notifications'
import PageHeader from '@/components/manage/PageHeader'
import GeneralTab from '@/components/manage/settings/tabs/GeneralTab'
import AppearanceTab from '@/components/manage/settings/tabs/AppearanceTab'
import MonitoringTab from '@/components/manage/settings/tabs/MonitoringTab'
import CodeTab from '@/components/manage/settings/tabs/CodeTab'
import TimeTab from '@/components/manage/settings/tabs/TimeTab'
import type { ManageSettings } from '@/lib/settings'

export const metadata = {
  title: 'Settings',
}


const TABS = [
  { id: 'general', label: 'General', permission: 'settings.general' },
  { id: 'appearance', label: 'Appearance', permission: 'settings.appearance' },
  { id: 'monitoring', label: 'Monitoring', permission: 'settings.monitoring' },
  { id: 'docker', label: 'Docker', permission: 'settings.docker' },
  { id: 'time', label: 'Time & region', permission: 'settings.time' },
  { id: 'code', label: 'Themes', permission: 'settings.code' },
  { id: 'notifications', label: 'Notifications', permission: 'settings.notifications' },
  { id: 'email', label: 'Email', permission: 'system.email' },
]



function NotificationsTab({ notifications, templates, siteName }: { notifications: NotificationSettings; templates: TemplatesView; siteName: string }) {
  return (
    <>
      <section className="manage-panel">
        <h2>Integrations</h2>
        <p className="panel-intro">
          Where messages go when something happens. Configure a channel, then turn it on or off with its switch without losing its settings. Only
          people with the Notifications permission can see or change this.
        </p>
        <NotificationsForm settings={notifications} siteName={siteName} />
      </section>
      <section className="manage-panel activity-panel">
        <div className="activity-panel-head">
          <h2>Message templates</h2>
          <p className="panel-intro">
            The wording of every message: notifications in your channels and by email, and account emails like password reset links and sign-in
            codes. Turn a message off to stop sending it.
          </p>
        </div>
        <TemplateList templates={templates.templates} />
      </section>
    </>
  )
}


export default async function SettingsPage({ searchParams }: { searchParams: Promise<{ tab?: string }> }) {
  const user = await requireUser()
  const tabs = TABS.filter(function (option) {
    return can(user, option.permission)
  })
  if (tabs.length === 0) {
    redirect('/manage')
  }
  const { tab } = await searchParams

  if (tabs.length === 1 && tabs[0].id === 'notifications') {
    const onlyNotifications = await manageFetch<NotificationSettings>('/notifications')
    const onlyTemplates = await manageFetch<TemplatesView>('/notifications/templates')
    return (
      <div className="manage-page">
        <PageHeader title="Settings" description="Where the status page sends notifications." />
        <NotificationsTab notifications={onlyNotifications} templates={onlyTemplates} siteName={(await getSiteConfig()).siteName} />
      </div>
    )
  }

  const settings = await manageFetch<ManageSettings>('/settings')
  const defaults = envDefaults()

  let activeTab = tabs[0].id
  for (const option of tabs) {
    if (option.id === tab) {
      activeTab = option.id
    }
  }

  let seenIp: string | null = null
  let privatePage: { enabled: boolean; has_password: boolean } | null = null
  if (activeTab === 'general') {
    const store = await headers()
    seenIp = await clientIp(store.get('x-forwarded-for'), store.get('x-aerostat-peer'))
    privatePage = await manageFetch<{ enabled: boolean; has_password: boolean }>('/settings/private-page')
  }

  let dockerHosts: DockerHostsResponse | null = null
  if (activeTab === 'docker') {
    try {
      dockerHosts = await manageFetch<DockerHostsResponse>('/docker-hosts')
    } catch {
      dockerHosts = null
    }
  }

  let notifications: NotificationSettings | null = null
  let templates: TemplatesView | null = null
  let email: EmailInfo | null = null
  let emailLayout: EmailLayoutData | null = null
  if (activeTab === 'email') {
    email = await manageFetch<EmailInfo>('/email')
    emailLayout = await manageFetch<EmailLayoutData>('/email/layout')
  }
  let codeThemes: CodeTheme[] = []
  if (activeTab === 'code' || activeTab === 'appearance') {
    codeThemes = await manageFetch<CodeTheme[]>('/code-themes')
  }
  if (activeTab === 'notifications') {
    notifications = await manageFetch<NotificationSettings>('/notifications')
    templates = await manageFetch<TemplatesView>('/notifications/templates')
  }

  let timezone = settings.defaults.timezone
  if (settings.values.timezone) {
    timezone = settings.values.timezone
  }
  const timezones = Intl.supportedValuesOf('timeZone')
  if (!timezones.includes('UTC')) {
    timezones.unshift('UTC')
  }

  let logoPreview: string | null = null
  if (settings.logo_version) {
    logoPreview = '/branding/logo?v=' + settings.logo_version
  } else {
    logoPreview = '/brand/logo.svg'
  }
  let faviconPreview: string | null = null
  if (settings.favicon_version) {
    faviconPreview = '/branding/favicon?v=' + settings.favicon_version
  }

  return (
    <div className="manage-page">
      <PageHeader title="Settings" description="Leave a field empty to use the default from your .env file." />

      <nav className="settings-tabs" aria-label="Settings sections">
        {tabs.map(function (option) {
          let className = ''
          if (option.id === activeTab) {
            className = 'active'
          }
          return (
            <Link href={'/manage/settings?tab=' + option.id} className={className} key={option.id}>
              {option.label}
            </Link>
          )
        })}
      </nav>

      {activeTab === 'general' && <GeneralTab settings={settings} defaults={defaults} isAdmin={user.is_admin} seenIp={seenIp} privatePage={privatePage} />}

      {activeTab === 'appearance' && <AppearanceTab settings={settings} defaults={defaults} logoPreview={logoPreview} faviconPreview={faviconPreview} codeThemes={codeThemes} />}

      {activeTab === 'docker' && dockerHosts && (
        <DockerHosts data={dockerHosts} canEdit={can(user, 'settings.docker')} />
      )}

      {activeTab === 'monitoring' && <MonitoringTab settings={settings} />}

      {activeTab === 'notifications' && notifications && templates && <NotificationsTab notifications={notifications} templates={templates} siteName={(await getSiteConfig()).siteName} />}

      {activeTab === 'email' && email && emailLayout && <EmailSettings email={email} layout={emailLayout} defaultTo={user.email || ''} />}

      {activeTab === 'code' && <CodeTab themes={codeThemes} />}

      {activeTab === 'time' && <TimeTab timezone={timezone} timezones={timezones} />}
    </div>
  )
}
