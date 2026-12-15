import { cache } from 'react'

export interface AnalyticsConfig {
  provider: string
  id: string
  url: string | null
}

export interface SiteConfig {
  siteName: string
  description: string
  contactUrl: string | null
  companyName: string | null
  companyUrl: string | null
  accentColor: string
  customAccent: string | null
  timezone: string
  faviconUrl: string | null
  hiddenNotices: string[]
  hidePoweredBy: boolean
  theme: string
  themeColors: unknown
  customCss: string | null
  customHeader: string | null
  customFooter: string | null
  customJs: string | null
  panelCss: string | null
  panelHeader: string | null
  panelFooter: string | null
  panelJs: string | null
  subscribeEmail: boolean
  privatePage: boolean
  analytics: AnalyticsConfig | null
  replaceHeader: boolean
}

interface PublicSettings {
  site_name: string | null
  site_description: string | null
  contact_url: string | null
  company_name: string | null
  company_url: string | null
  primary_color: string | null
  timezone: string
  hidden_notices?: string[]
  hide_powered_by?: boolean
  private_page?: boolean
  theme?: string
  theme_colors?: unknown
  custom_css?: string | null
  custom_header?: string | null
  custom_footer?: string | null
  custom_js?: string | null
  panel_css?: string | null
  panel_header?: string | null
  panel_footer?: string | null
  panel_js?: string | null
  logo_version: number | null
  favicon_version: number | null
  subscribe_email?: boolean
  analytics?: AnalyticsConfig | null
  replace_header?: boolean
}

export function defaultDescription(siteName: string): string {
  return 'Live status, incidents and planned maintenance for ' + siteName + '.'
}

export function envDefaults(): SiteConfig {
  let siteName = 'AeroStat'
  if (process.env.SITE_NAME) {
    siteName = process.env.SITE_NAME
  }
  let accentColor = '#1678c2'
  let customAccent: string | null = null
  if (process.env.PRIMARY_COLOR) {
    accentColor = process.env.PRIMARY_COLOR
    customAccent = process.env.PRIMARY_COLOR
  }
  let contactUrl: string | null = null
  if (process.env.CONTACT_URL) {
    contactUrl = process.env.CONTACT_URL
  }
  return {
    siteName,
    description: defaultDescription(siteName),
    contactUrl,
    companyName: null,
    companyUrl: null,
    accentColor,
    customAccent,
    timezone: 'UTC',
    faviconUrl: null,
    hiddenNotices: [],
    hidePoweredBy: false,
    theme: 'default',
    themeColors: {},
    customCss: null,
    customHeader: null,
    customFooter: null,
    customJs: null,
    panelCss: null,
    panelHeader: null,
    panelFooter: null,
    panelJs: null,
    subscribeEmail: false,
    privatePage: false,
    analytics: null,
    replaceHeader: false,
  }
}

export const getSiteConfig = cache(async function (): Promise<SiteConfig> {
  const config = envDefaults()
  let settings: PublicSettings
  try {
    const res = await fetch(process.env.API_URL + '/api/settings', { cache: 'no-store' })
    if (!res.ok) {
      return config
    }
    settings = await res.json()
  } catch {
    return config
  }

  if (settings.site_name) {
    config.siteName = settings.site_name
    config.description = defaultDescription(settings.site_name)
  }
  if (settings.site_description) {
    config.description = settings.site_description
  }
  if (settings.contact_url) {
    config.contactUrl = settings.contact_url
  }
  if (settings.company_name) {
    config.companyName = settings.company_name
  }
  if (settings.company_url) {
    config.companyUrl = settings.company_url
  }
  if (settings.primary_color) {
    config.accentColor = settings.primary_color
    config.customAccent = settings.primary_color
  }
  if (settings.theme_colors !== null && settings.theme_colors !== undefined) {
    config.customAccent = null
  }
  if (settings.timezone) {
    config.timezone = settings.timezone
  }
  if (settings.hidden_notices) {
    config.hiddenNotices = settings.hidden_notices
  }
  if (settings.hide_powered_by) {
    config.hidePoweredBy = true
  }
  if (settings.theme) {
    config.theme = settings.theme
  }
  if (settings.theme_colors) {
    config.themeColors = settings.theme_colors
  }
  if (settings.custom_css) {
    config.customCss = settings.custom_css
  }
  if (settings.custom_header) {
    config.customHeader = settings.custom_header
  }
  if (settings.custom_footer) {
    config.customFooter = settings.custom_footer
  }
  if (settings.custom_js) {
    config.customJs = settings.custom_js
  }
  if (settings.panel_css) {
    config.panelCss = settings.panel_css
  }
  if (settings.panel_header) {
    config.panelHeader = settings.panel_header
  }
  if (settings.panel_footer) {
    config.panelFooter = settings.panel_footer
  }
  if (settings.panel_js) {
    config.panelJs = settings.panel_js
  }
  if (settings.subscribe_email) {
    config.subscribeEmail = true
  }
  if (settings.private_page) {
    config.privatePage = true
  }
  if (settings.analytics) {
    config.analytics = settings.analytics
  }
  if (settings.replace_header) {
    config.replaceHeader = true
  }
  if (settings.favicon_version) {
    config.faviconUrl = '/branding/favicon?v=' + settings.favicon_version
  }
  return config
})
