import { getPublicStatus, type OverallStatus, type PublicServiceStatus, type PublicStatus } from '@/lib/public-status'

const GREEN = '#2ea043'
const YELLOW = '#d29922'
const RED = '#e5484d'
const BLUE = '#1678c2'
const LIME = '#97ca00'
const GREY = '#8b949e'

const OVERALL: Record<OverallStatus, { text: string; color: string }> = {
  operational: { text: 'operational', color: GREEN },
  degraded: { text: 'degraded', color: YELLOW },
  outage: { text: 'outage', color: RED },
  maintenance: { text: 'maintenance', color: BLUE },
  no_services: { text: 'no data', color: GREY },
}

const SERVICE: Record<PublicServiceStatus, { text: string; color: string }> = {
  online: { text: 'up', color: GREEN },
  offline: { text: 'down', color: RED },
  pending: { text: 'pending', color: GREY },
  paused: { text: 'paused', color: GREY },
}

function escapeXml(text: string): string {
  return text.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;')
}

const STYLES = ['flat', 'flat-square', 'plastic', 'for-the-badge']

function textWidth(text: string, style: string): number {
  if (style === 'for-the-badge') {
    return Math.ceil(text.length * 8.4) + 24
  }
  return Math.ceil(text.length * 7) + 12
}

function badge(rawLabel: string, rawMessage: string, color: string, style: string): string {
  let label = rawLabel
  let message = rawMessage
  let height = 20
  let radius = 3
  let fontSize = 11
  let weight = 'normal'
  let spacing = '0'
  let shine = '<linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#bbb" stop-opacity=".1"/><stop offset="1" stop-opacity=".1"/></linearGradient>'
  if (style === 'flat-square') {
    radius = 0
    shine = ''
  } else if (style === 'plastic') {
    height = 18
    radius = 4
    shine = '<linearGradient id="s" x2="0" y2="100%"><stop offset="0" stop-color="#fff" stop-opacity=".7"/><stop offset=".1" stop-color="#aaa" stop-opacity=".1"/><stop offset=".9" stop-opacity=".3"/><stop offset="1" stop-opacity=".5"/></linearGradient>'
  } else if (style === 'for-the-badge') {
    height = 28
    radius = 0
    fontSize = 10
    weight = 'bold'
    spacing = '1'
    shine = ''
    label = label.toUpperCase()
    message = message.toUpperCase()
  }
  const labelWidth = textWidth(label, style)
  const messageWidth = textWidth(message, style)
  const width = labelWidth + messageWidth
  const safeLabel = escapeXml(label)
  const safeMessage = escapeXml(message)
  const labelX = labelWidth / 2
  const messageX = labelWidth + messageWidth / 2
  const textY = Math.round(height / 2 + fontSize / 2 - 1)
  let shineRect = ''
  if (shine) {
    shineRect = `<rect width="${width}" height="${height}" fill="url(#s)"/>`
  }
  let shadow = ''
  if (style !== 'for-the-badge') {
    shadow = `<text x="${labelX}" y="${textY + 1}" fill="#010101" fill-opacity=".3">${safeLabel}</text><text x="${messageX}" y="${textY + 1}" fill="#010101" fill-opacity=".3">${safeMessage}</text>`
  }
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" role="img" aria-label="${safeLabel}: ${safeMessage}">
<title>${safeLabel}: ${safeMessage}</title>
${shine}
<clipPath id="r"><rect width="${width}" height="${height}" rx="${radius}" fill="#fff"/></clipPath>
<g clip-path="url(#r)"><rect width="${labelWidth}" height="${height}" fill="#555"/><rect x="${labelWidth}" width="${messageWidth}" height="${height}" fill="${color}"/>${shineRect}</g>
<g fill="#fff" text-anchor="middle" font-family="Verdana,Geneva,DejaVu Sans,sans-serif" font-size="${fontSize}" font-weight="${weight}" letter-spacing="${spacing}">
${shadow}<text x="${labelX}" y="${textY}">${safeLabel}</text><text x="${messageX}" y="${textY}">${safeMessage}</text>
</g>
</svg>`
}

interface BadgeData {
  uptime_1d: number | null
  uptime_7d: number | null
  uptime_30d: number | null
  response_ms: number | null
  cert_expires_at: string | null
}

async function badgeData(serviceId: string): Promise<BadgeData | null> {
  try {
    const res = await fetch(process.env.API_URL + '/api/uptime/' + encodeURIComponent(serviceId) + '/badge', { cache: 'no-store' })
    if (!res.ok) {
      return null
    }
    return await res.json()
  } catch {
    return null
  }
}

function uptimeColor(percent: number): string {
  if (percent >= 99.9) {
    return GREEN
  }
  if (percent >= 99) {
    return LIME
  }
  if (percent >= 95) {
    return YELLOW
  }
  return RED
}

function percentText(percent: number): string {
  if (percent >= 99.995) {
    return '100%'
  }
  return (Math.floor(percent * 100) / 100).toString() + '%'
}

function numberBadge(kind: string, period: string, data: BadgeData, label: string, style: string): string {
  if (kind === 'response') {
    if (data.response_ms === null) {
      return badge(label || 'response', 'no data', GREY, style)
    }
    const ms = Math.round(data.response_ms)
    let color = GREEN
    if (ms >= 1000) {
      color = RED
    } else if (ms >= 300) {
      color = YELLOW
    }
    return badge(label || 'response', ms + ' ms', color, style)
  }
  if (kind === 'cert') {
    if (data.cert_expires_at === null) {
      return badge(label || 'certificate', 'no data', GREY, style)
    }
    const days = Math.floor((new Date(data.cert_expires_at).getTime() - Date.now()) / 86400000)
    if (days < 0) {
      return badge(label || 'certificate', 'expired', RED, style)
    }
    let color = GREEN
    if (days <= 7) {
      color = RED
    } else if (days <= 30) {
      color = YELLOW
    }
    let text = days + ' days'
    if (days === 1) {
      text = '1 day'
    }
    return badge(label || 'certificate', text, color, style)
  }
  let percent = data.uptime_7d
  if (period === '1d') {
    percent = data.uptime_1d
  } else if (period === '30d') {
    percent = data.uptime_30d
  }
  const defaultLabel = 'uptime ' + period
  if (percent === null) {
    return badge(label || defaultLabel, 'no data', GREY, style)
  }
  return badge(label || defaultLabel, percentText(percent), uptimeColor(percent), style)
}

function svgResponse(svg: string, maxAge: number) {
  return new Response(svg, {
    headers: {
      'content-type': 'image/svg+xml; charset=utf-8',
      'cache-control': 'public, max-age=' + maxAge,
      'access-control-allow-origin': '*',
      'x-content-type-options': 'nosniff',
    },
  })
}

export async function GET(request: Request) {
  const params = new URL(request.url).searchParams
  const serviceId = params.get('service')
  const label = (params.get('label') || '').trim().slice(0, 40)
  let style = params.get('style') || 'flat'
  if (!STYLES.includes(style)) {
    style = 'flat'
  }
  const kind = params.get('type') || 'status'
  let period = params.get('period') || '7d'
  if (!['1d', '7d', '30d'].includes(period)) {
    period = '7d'
  }

  if (serviceId && (kind === 'uptime' || kind === 'response' || kind === 'cert')) {
    const data = await badgeData(serviceId)
    if (!data) {
      return svgResponse(badge(label || 'status', 'unknown service', GREY, style), 60)
    }
    return svgResponse(numberBadge(kind, period, data, label, style), 300)
  }

  let status: PublicStatus | null = null
  try {
    status = await getPublicStatus()
  } catch {
    status = null
  }
  if (!status) {
    return svgResponse(badge(label || 'status', 'unavailable', GREY, style), 30)
  }

  if (serviceId) {
    const service = status.services.find(function (item) {
      return item.id === serviceId
    })
    if (!service) {
      return svgResponse(badge(label || 'status', 'unknown service', GREY, style), 60)
    }
    let look = SERVICE[service.status]
    if (service.status === 'online' && service.slow) {
      look = { text: 'degraded', color: YELLOW }
    }
    return svgResponse(badge(label || service.name, look.text, look.color, style), 60)
  }

  const look = OVERALL[status.status]
  return svgResponse(badge(label || 'status', look.text, look.color, style), 60)
}
