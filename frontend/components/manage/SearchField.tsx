'use client'

import { usePathname, useRouter } from 'next/navigation'
import { useEffect, useRef, useState } from 'react'
import { Search } from '@/components/icons'

const WAIT_MS = 300

export default function SearchField({
  value,
  params,
  label,
  className,
}: {
  value: string
  params: Record<string, string>
  label: string
  className?: string
}) {
  const router = useRouter()
  const pathname = usePathname()
  const [text, setText] = useState(value)
  const timer = useRef<number | null>(null)

  useEffect(
    function () {
      return function () {
        if (timer.current !== null) {
          window.clearTimeout(timer.current)
        }
      }
    },
    [],
  )

  function go(next: string) {
    const search = new URLSearchParams()
    for (const [key, item] of Object.entries(params)) {
      if (item) {
        search.set(key, item)
      }
    }
    if (next.trim()) {
      search.set('q', next.trim())
    }
    let href = pathname
    const query = search.toString()
    if (query) {
      href = pathname + '?' + query
    }
    router.replace(href, { scroll: false })
  }

  function change(event: React.ChangeEvent<HTMLInputElement>) {
    const next = event.target.value
    setText(next)
    if (timer.current !== null) {
      window.clearTimeout(timer.current)
    }
    timer.current = window.setTimeout(function () {
      go(next)
    }, WAIT_MS)
  }

  function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault()
    if (timer.current !== null) {
      window.clearTimeout(timer.current)
    }
    go(text)
  }

  let classes = 'activity-search'
  if (className) {
    classes = classes + ' ' + className
  }

  return (
    <form className={classes} role="search" onSubmit={submit}>
      <Search />
      <input type="search" name="q" value={text} onChange={change} placeholder="Search…" aria-label={label} maxLength={100} />
    </form>
  )
}
