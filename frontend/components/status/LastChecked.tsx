'use client'

import { useEffect, useState } from 'react'
import { useLive } from '@/lib/live'
import { currentTimeMs, formatAgo } from '@/lib/time'

const TICK_MS = 1000

/** "Last checked 2 minutes ago", kept current by the checks the live stream reports. */
export default function LastChecked({ checkedAt, renderedAt }: { checkedAt: string; renderedAt: number }) {
  const [now, setNow] = useState(renderedAt)
  const [heard, setHeard] = useState('')

  useLive('/api/live', function (type, data) {
    if (type !== 'check') {
      return
    }
    try {
      const at = JSON.parse(data).at
      if (typeof at === 'string') {
        setHeard(at)
      }
    } catch {
      return
    }
  })

  useEffect(function () {
    const tick = window.setInterval(function () {
      setNow(currentTimeMs())
    }, TICK_MS)
    return function () {
      window.clearInterval(tick)
    }
  }, [])

  let latest = checkedAt
  if (heard && new Date(heard).getTime() > new Date(checkedAt).getTime()) {
    latest = heard
  }

  return (
    <p className="last-checked">
      Last checked{' '}
      <time dateTime={latest} title={new Date(latest).toUTCString()}>
        {formatAgo(now - new Date(latest).getTime())}
      </time>
    </p>
  )
}
