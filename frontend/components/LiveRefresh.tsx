'use client'

import { useRouter } from 'next/navigation'
import { useEffect, useRef } from 'react'
import { useLive, type LiveType } from '@/lib/live'

const SPREAD_MS = 1000

/**
 * Reloads the page's server data when a live event arrives. Bursts of events, like many checks at once,
 * lead to one reload at most every `gapMs`. A random delay of up to a second spreads the reloads of
 * many open tabs. `fallbackMs` reloads now and then anyway, for things that change with time alone,
 * like uptime bars.
 */
export default function LiveRefresh({ url, types, gapMs, fallbackMs }: { url: string; types: LiveType[]; gapMs: number; fallbackMs?: number }) {
  const router = useRouter()
  const timer = useRef<number | null>(null)
  const last = useRef(0)

  useLive(url, function (type) {
    if (!types.includes(type) || timer.current !== null) {
      return
    }
    const wait = Math.max(0, last.current + gapMs - Date.now()) + Math.random() * SPREAD_MS
    timer.current = window.setTimeout(function () {
      timer.current = null
      last.current = Date.now()
      router.refresh()
    }, wait)
  })

  useEffect(
    function () {
      let fallback: number | null = null
      if (fallbackMs) {
        fallback = window.setInterval(function () {
          if (document.visibilityState === 'visible') {
            router.refresh()
          }
        }, fallbackMs)
      }
      return function () {
        if (fallback !== null) {
          window.clearInterval(fallback)
        }
        if (timer.current !== null) {
          window.clearTimeout(timer.current)
          timer.current = null
        }
      }
    },
    [router, fallbackMs],
  )

  return null
}
