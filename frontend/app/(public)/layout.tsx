import Script from 'next/script'
import type { ReactNode } from 'react'
import Analytics from '@/components/layout/Analytics'
import SiteHeader from '@/components/layout/SiteHeader'
import PoweredBy from '@/components/layout/PoweredBy'
import TimezonePicker from '@/components/layout/TimezonePicker'
import { getSiteConfig } from '@/lib/branding'
import { zoneAbbreviation } from '@/lib/time'
import { getDisplayTime } from '@/lib/visitor-time'

export default async function PublicLayout({ children }: { children: ReactNode }) {
  const config = await getSiteConfig()
  const display = await getDisplayTime()

  const zoneName = display.timezone.replaceAll('_', ' ')
  const abbreviation = zoneAbbreviation(display.timezone)
  let label = abbreviation + ' (' + zoneName + ')'
  if (abbreviation === zoneName) {
    label = zoneName
  }
  const zones = Intl.supportedValuesOf('timeZone')

  return (
    <>
      {config.customCss && <style id="custom-css" dangerouslySetInnerHTML={{ __html: config.customCss }} />}
      <SiteHeader siteName={config.siteName} contactUrl={config.contactUrl} companyUrl={config.companyUrl} subscribe={config.subscribeEmail} />
      {config.customHeader && <div id="custom-header" dangerouslySetInnerHTML={{ __html: config.customHeader }} />}
      <main>{children}</main>
      <footer className="public-footer">
        {config.customFooter && <div id="custom-footer" dangerouslySetInnerHTML={{ __html: config.customFooter }} />}
        <TimezonePicker label={label} siteTimezone={display.siteTimezone} choice={display.choice} zones={zones} />
        {!config.hidePoweredBy && <PoweredBy />}
      </footer>
      {config.analytics && <Analytics config={config.analytics} />}
      {config.customJs && (
        <Script id="custom-js" strategy="afterInteractive">
          {config.customJs}
        </Script>
      )}
    </>
  )
}
