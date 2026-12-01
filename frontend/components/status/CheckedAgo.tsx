'use client'

import { useEffect, useState } from 'react'
import { currentTimeMs } from '@/lib/time'

const TICK_MS = 15000

function shortAgo(ms: number): string {
  const seconds = Math.max(0, Math.floor(ms / 1000))
  if (seconds < 10) {
    return 'just now'
  }
  if (seconds < 60) {
    return seconds + 's ago'
  }
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) {
    return minutes + 'm ago'
  }
  const hours = Math.floor(minutes / 60)
  if (hours < 24) {
    return hours + 'h ago'
  }
  return Math.floor(hours / 24) + 'd ago'
}

export default function CheckedAgo({ checkedAt, renderedAt }: { checkedAt: string; renderedAt: number }) {
  const [now, setNow] = useState(renderedAt)

  useEffect(function () {
    const tick = window.setInterval(function () {
      setNow(currentTimeMs())
    }, TICK_MS)
    return function () {
      window.clearInterval(tick)
    }
  }, [])

  const checked = new Date(checkedAt)

  return (
    <time dateTime={checkedAt} title={'Last checked ' + checked.toUTCString()}>
      {shortAgo(now - checked.getTime())}
    </time>
  )
}
