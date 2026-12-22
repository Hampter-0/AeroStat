import Script from 'next/script'
import type { ReactNode } from 'react'
import Analytics from '@/components/layout/Analytics'
import LiveRefresh from '@/components/LiveRefresh'
import CustomHeader from '@/components/layout/CustomHeader'
import SiteHeader from '@/components/layout/SiteHeader'
import PoweredBy from '@/components/layout/PoweredBy'
import TimezonePicker from '@/components/layout/TimezonePicker'
import { getSiteConfig } from '@/lib/branding'
import { pageBase } from '@/lib/page'
import { zoneAbbreviation } from '@/lib/time'
import { getDisplayTime } from '@/lib/visitor-time'

export default async function PublicLayout({ children }: { children: ReactNode }) {
  const config = await getSiteConfig()
  const base = await pageBase()
  const display = await getDisplayTime()

  const zoneName = display.timezone.replaceAll('_', ' ')
  const abbreviation = zoneAbbreviation(display.timezone)
  let label = abbreviation + ' (' + zoneName + ')'
  if (abbreviation === zoneName) {
    label = zoneName
  }
  const zones = Intl.supportedValuesOf('timeZone')
  const replaced = config.replaceHeader && config.customHeader !== null

  return (
    <>
      {config.customCss && <style id="custom-css" dangerouslySetInnerHTML={{ __html: config.customCss }} />}
      {replaced && config.customHeader && <CustomHeader html={config.customHeader} subscribe={config.subscribeEmail} />}
      {!replaced && <SiteHeader siteName={config.siteName} contactUrl={config.contactUrl} companyUrl={config.companyUrl} subscribe={config.subscribeEmail} />}
      {!replaced && config.customHeader && <CustomHeader html={config.customHeader} subscribe={false} />}
      <main>{children}</main>
      <LiveRefresh url={base + '/api/live'} types={['status']} gapMs={2000} fallbackMs={5 * 60 * 1000} />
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
