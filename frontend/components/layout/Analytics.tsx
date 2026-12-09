import Script from 'next/script'
import type { AnalyticsConfig } from '@/lib/branding'

function base(url: string | null, fallback: string): string {
  let address = fallback
  if (url) {
    address = url
  }
  return address.replace(/\/+$/, '')
}

export default function Analytics({ config }: { config: AnalyticsConfig }) {
  if (config.provider === 'plausible') {
    return <Script id="analytics" strategy="afterInteractive" src={base(config.url, 'https://plausible.io') + '/js/script.js'} data-domain={config.id} />
  }
  if (config.provider === 'umami') {
    return <Script id="analytics" strategy="afterInteractive" src={base(config.url, '') + '/script.js'} data-website-id={config.id} />
  }
  if (config.provider === 'matomo') {
    const tracker = JSON.stringify(base(config.url, '') + '/')
    const site = JSON.stringify(config.id)
    return (
      <Script id="analytics" strategy="afterInteractive">
        {'var _paq = window._paq = window._paq || [];_paq.push(["trackPageView"]);_paq.push(["enableLinkTracking"]);(function(){var u=' +
          tracker +
          ';_paq.push(["setTrackerUrl",u+"matomo.php"]);_paq.push(["setSiteId",' +
          site +
          ']);var g=document.createElement("script");g.async=true;g.src=u+"matomo.js";document.head.appendChild(g);})();'}
      </Script>
    )
  }
  if (config.provider === 'google') {
    const id = JSON.stringify(config.id)
    return (
      <>
        <Script id="analytics" strategy="afterInteractive" src={'https://www.googletagmanager.com/gtag/js?id=' + encodeURIComponent(config.id)} />
        <Script id="analytics-config" strategy="afterInteractive">
          {'window.dataLayer=window.dataLayer||[];function gtag(){dataLayer.push(arguments)}gtag("js",new Date());gtag("config",' + id + ');'}
        </Script>
      </>
    )
  }
  return null
}
